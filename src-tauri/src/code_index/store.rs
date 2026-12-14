use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{params, Connection, ErrorCode, OpenFlags, TransactionBehavior};

use super::language::IndexError;
use super::model::*;
use super::resolve::*;

/// Bump when the tables change: an index with another version is thrown away and rebuilt (it is
/// only a cache of the project, so nothing is lost).
const SCHEMA_VERSION: i64 = 1;

const SCHEMA: &str = "
CREATE TABLE files(
  id INTEGER PRIMARY KEY, path TEXT NOT NULL UNIQUE, mtime_ms INTEGER NOT NULL, size INTEGER NOT NULL,
  syntax_errors INTEGER NOT NULL, default_export INTEGER);
CREATE TABLE symbols(
  file_id INTEGER NOT NULL REFERENCES files(id) ON DELETE CASCADE, idx INTEGER NOT NULL, name TEXT NOT NULL,
  kind TEXT NOT NULL, start_line INTEGER NOT NULL, end_line INTEGER NOT NULL, exported INTEGER NOT NULL,
  parent INTEGER, PRIMARY KEY(file_id, idx));
CREATE INDEX symbols_name ON symbols(name COLLATE NOCASE);
CREATE TABLE export_aliases(
  file_id INTEGER NOT NULL REFERENCES files(id) ON DELETE CASCADE, public TEXT NOT NULL, symbol_idx INTEGER NOT NULL);
CREATE TABLE imports(
  file_id INTEGER NOT NULL REFERENCES files(id) ON DELETE CASCADE, idx INTEGER NOT NULL, specifier TEXT NOT NULL,
  kind TEXT NOT NULL, type_only INTEGER NOT NULL, line INTEGER NOT NULL, bindings TEXT NOT NULL,
  resolved TEXT, resolved_path TEXT, PRIMARY KEY(file_id, idx));
CREATE TABLE calls(
  file_id INTEGER NOT NULL REFERENCES files(id) ON DELETE CASCADE, idx INTEGER NOT NULL, callee TEXT NOT NULL,
  line INTEGER NOT NULL, caller INTEGER, local INTEGER NOT NULL, confidence TEXT, target_file TEXT,
  target_symbol INTEGER, candidates TEXT, PRIMARY KEY(file_id, idx));
CREATE INDEX calls_target ON calls(target_file, target_symbol);
";

/// Forgets the links of calls (in any file) that point into the files with paths in [?1, ?2):
/// their target or candidate symbol numbers are only valid for the version of the file they were
/// resolved against. NULL confidence means "not resolved yet", so the next run resolves them again.
// `instr` is a cheap pre-filter so json_each only runs on rows that mention a matching path.
const CLEAR_LINKS_INTO: &str = "UPDATE calls SET confidence = NULL, target_file = NULL, target_symbol = NULL, candidates = NULL \
     WHERE (target_file >= ?1 AND target_file < ?2) \
        OR (candidates IS NOT NULL AND instr(candidates, ?3) > 0 AND EXISTS( \
            SELECT 1 FROM json_each(calls.candidates) WHERE json_extract(value, '$[0]') >= ?1 AND json_extract(value, '$[0]') < ?2))";

/// The [low, high) path range holding exactly `rel` ("a.ts" sorts right before "a.ts\0"),
/// plus the text to pre-filter candidates by.
fn exact_range(rel: &str) -> (String, String, String) {
    (rel.to_string(), format!("{rel}\0"), rel.to_string())
}

/// The range of every path inside folder `dir_rel` (see `remove_prefix`).
fn folder_range(dir_rel: &str) -> (String, String, String) {
    (format!("{dir_rel}/"), format!("{dir_rel}0"), format!("{dir_rel}/"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexStats {
    pub files: usize,
    pub symbols: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolRow {
    pub name: String,
    pub kind: SymbolKind,
    pub rel_path: String,
    pub line: u32,
}

/// The persisted index (one SQLite file per project, outside the project folder).
pub struct Store {
    conn: Connection,
}

/// Why opening failed: a damaged or outdated file is rebuilt; anything else (a busy database, a
/// permissions problem) is reported and the file is left alone.
enum OpenFailure {
    Rebuild,
    Other(IndexError),
}

fn classify(e: rusqlite::Error) -> OpenFailure {
    match &e {
        rusqlite::Error::SqliteFailure(f, _) if matches!(f.code, ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt) => {
            OpenFailure::Rebuild
        }
        _ => OpenFailure::Other(e.into()),
    }
}

impl Store {
    /// Opens the index database, creating it, or rebuilding it if it is damaged or from another
    /// schema version. Runs an integrity check, so use `connect` for short-lived extra connections.
    pub fn open(db_path: &Path) -> Result<Store, IndexError> {
        Self::open_with(db_path, true)
    }

    /// Like `open` without the (slower) integrity check, for the file watcher and queries.
    pub fn connect(db_path: &Path) -> Result<Store, IndexError> {
        Self::open_with(db_path, false)
    }

    /// For read-only queries (search, Used by) that may run while the indexer is still creating or
    /// rebuilding the file: never creates, migrates or deletes anything. `None` = no usable index yet.
    // LEARN: opening without SQLITE_OPEN_CREATE means a missing file is an error, not a new empty one.
    pub fn open_for_query(db_path: &Path) -> Result<Option<Store>, IndexError> {
        if !db_path.exists() {
            return Ok(None);
        }
        let conn = Connection::open_with_flags(db_path, OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
        conn.busy_timeout(Duration::from_secs(5))?;
        let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        Ok((version == SCHEMA_VERSION).then_some(Store { conn }))
    }

    fn open_with(db_path: &Path, check: bool) -> Result<Store, IndexError> {
        if let Some(dir) = db_path.parent() {
            fs::create_dir_all(dir)?;
        }
        match Self::try_open(db_path, check) {
            Ok(store) => Ok(store),
            Err(OpenFailure::Other(e)) => Err(e),
            Err(OpenFailure::Rebuild) => {
                for suffix in ["", "-wal", "-shm"] {
                    let mut name = db_path.as_os_str().to_os_string();
                    name.push(suffix);
                    let _ = fs::remove_file(PathBuf::from(name));
                }
                Self::try_open(db_path, check).map_err(|f| match f {
                    OpenFailure::Other(e) => e,
                    OpenFailure::Rebuild => IndexError::Store("could not rebuild the index database".into()),
                })
            }
        }
    }

    fn try_open(db_path: &Path, check: bool) -> Result<Store, OpenFailure> {
        let mut conn = Connection::open(db_path).map_err(classify)?;
        conn.busy_timeout(Duration::from_secs(5)).map_err(classify)?;
        // WAL lets the UI read while the indexer writes.
        conn.query_row("PRAGMA journal_mode=WAL", [], |r| r.get::<_, String>(0)).map_err(classify)?;
        conn.execute_batch("PRAGMA synchronous=NORMAL; PRAGMA foreign_keys=ON;").map_err(classify)?;
        let mut version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).map_err(classify)?;
        if version == 0 {
            // A fresh file. Tables and version are written in one write transaction, so another
            // connection sees either nothing or the finished schema, and two connections creating
            // it at once cannot both try (the second re-reads the version and finds it done).
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate).map_err(classify)?;
            version = tx.query_row("PRAGMA user_version", [], |r| r.get(0)).map_err(classify)?;
            if version == 0 {
                // If it already holds foreign tables, treat it as unusable and rebuild.
                tx.execute_batch(SCHEMA).map_err(|_| OpenFailure::Rebuild)?;
                tx.pragma_update(None, "user_version", SCHEMA_VERSION).map_err(classify)?;
                version = SCHEMA_VERSION;
            }
            tx.commit().map_err(classify)?;
        }
        if version != SCHEMA_VERSION {
            return Err(OpenFailure::Rebuild);
        } else if check {
            let verdict: String = conn.query_row("PRAGMA quick_check", [], |r| r.get(0)).map_err(classify)?;
            if verdict != "ok" {
                return Err(OpenFailure::Rebuild);
            }
        }
        Ok(Store { conn })
    }

    /// path -> (mtime in ms, size in bytes) of every indexed file.
    pub fn file_meta(&self) -> Result<HashMap<String, (i64, i64)>, IndexError> {
        let mut st = self.conn.prepare("SELECT path, mtime_ms, size FROM files")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, (r.get::<_, i64>(1)?, r.get::<_, i64>(2)?))))?;
        Ok(rows.collect::<Result<HashMap<_, _>, _>>()?)
    }

    pub fn replace_file(&mut self, rel: &str, mtime_ms: i64, size: i64, facts: &FileFacts) -> Result<(), IndexError> {
        // LEARN: a transaction makes all these inserts one atomic step: either the whole file is
        // stored or none of it (a crash or cancel never leaves half a file).
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM files WHERE path = ?1", [rel])?;
        let (lo, hi, needle) = exact_range(rel);
        tx.execute(CLEAR_LINKS_INTO, params![lo, hi, needle])?;
        tx.execute(
            "INSERT INTO files(path, mtime_ms, size, syntax_errors, default_export) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![rel, mtime_ms, size, facts.has_syntax_errors, facts.default_export.map(|i| i as i64)],
        )?;
        let id = tx.last_insert_rowid();
        {
            let mut st = tx.prepare("INSERT INTO symbols VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)")?;
            for (i, s) in facts.symbols.iter().enumerate() {
                st.execute(params![id, i as i64, s.name, s.kind.as_str(), s.start_line, s.end_line, s.exported, s.parent.map(|p| p as i64)])?;
            }
            let mut st = tx.prepare("INSERT INTO export_aliases VALUES (?1, ?2, ?3)")?;
            for (public, idx) in &facts.export_aliases {
                st.execute(params![id, public, *idx as i64])?;
            }
            let mut st = tx.prepare("INSERT INTO imports(file_id, idx, specifier, kind, type_only, line, bindings) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)")?;
            for (i, imp) in facts.imports.iter().enumerate() {
                let bindings: Vec<(&str, &str)> = imp.bindings.iter().map(|b| (b.imported.as_str(), b.local.as_str())).collect();
                let json = serde_json::to_string(&bindings).map_err(|e| IndexError::Store(e.to_string()))?;
                st.execute(params![id, i as i64, imp.specifier, imp.kind.as_str(), imp.type_only, imp.line, json])?;
            }
            let mut st = tx.prepare("INSERT INTO calls(file_id, idx, callee, line, caller, local) VALUES (?1, ?2, ?3, ?4, ?5, ?6)")?;
            for (i, c) in facts.calls.iter().enumerate() {
                st.execute(params![id, i as i64, c.callee, c.line, c.caller.map(|p| p as i64), c.local])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn remove_file(&mut self, rel: &str) -> Result<(), IndexError> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM files WHERE path = ?1", [rel])?;
        let (lo, hi, needle) = exact_range(rel);
        tx.execute(CLEAR_LINKS_INTO, params![lo, hi, needle])?;
        tx.commit()?;
        Ok(())
    }

    /// Removes every file under a directory (`dir_rel/...`). Returns how many.
    pub fn remove_prefix(&mut self, dir_rel: &str) -> Result<usize, IndexError> {
        // Paths "dir/..." sort between "dir/" and "dir0" ('0' is the character after '/'), which
        // avoids LIKE and its escaping rules and cannot match a sibling such as "dir2/x".
        let (lo, hi, needle) = folder_range(dir_rel);
        let tx = self.conn.transaction()?;
        let removed = tx.execute("DELETE FROM files WHERE path >= ?1 AND path < ?2", [&lo, &hi])?;
        tx.execute(CLEAR_LINKS_INTO, params![lo, hi, needle])?;
        tx.commit()?;
        Ok(removed)
    }

    pub fn load_all(&self) -> Result<Vec<IndexedFile>, IndexError> {
        let mut files: Vec<IndexedFile> = Vec::new();
        let mut position: HashMap<i64, usize> = HashMap::new();
        {
            let mut st = self.conn.prepare("SELECT id, path, syntax_errors, default_export FROM files ORDER BY id")?;
            let rows = st.query_map([], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, bool>(2)?, r.get::<_, Option<i64>>(3)?))
            })?;
            for row in rows {
                let (id, path, errors, default_export) = row?;
                position.insert(id, files.len());
                let facts = FileFacts { has_syntax_errors: errors, default_export: default_export.map(|i| i as usize), ..FileFacts::default() };
                files.push(IndexedFile { rel_path: path, facts });
            }
        }
        let bad = |what: &str| IndexError::Store(format!("unreadable {what} in the index"));
        {
            let mut st = self.conn.prepare("SELECT file_id, name, kind, start_line, end_line, exported, parent FROM symbols ORDER BY file_id, idx")?;
            let rows = st.query_map([], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, u32>(3)?, r.get::<_, u32>(4)?, r.get::<_, bool>(5)?, r.get::<_, Option<i64>>(6)?))
            })?;
            for row in rows {
                let (fid, name, kind, start_line, end_line, exported, parent) = row?;
                let kind = SymbolKind::parse(&kind).ok_or_else(|| bad("symbol kind"))?;
                if let Some(&i) = position.get(&fid) {
                    files[i].facts.symbols.push(Symbol { name, kind, start_line, end_line, exported, parent: parent.map(|p| p as usize) });
                }
            }
        }
        {
            let mut st = self.conn.prepare("SELECT file_id, public, symbol_idx FROM export_aliases ORDER BY rowid")?;
            let rows = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?)))?;
            for row in rows {
                let (fid, public, idx) = row?;
                if let Some(&i) = position.get(&fid) {
                    files[i].facts.export_aliases.push((public, idx as usize));
                }
            }
        }
        {
            let mut st = self.conn.prepare("SELECT file_id, specifier, kind, type_only, line, bindings FROM imports ORDER BY file_id, idx")?;
            let rows = st.query_map([], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, bool>(3)?, r.get::<_, u32>(4)?, r.get::<_, String>(5)?))
            })?;
            for row in rows {
                let (fid, specifier, kind, type_only, line, json) = row?;
                let kind = ImportKind::parse(&kind).ok_or_else(|| bad("import kind"))?;
                let pairs: Vec<(String, String)> = serde_json::from_str(&json).map_err(|_| bad("import bindings"))?;
                let bindings = pairs.into_iter().map(|(imported, local)| Binding { imported, local }).collect();
                if let Some(&i) = position.get(&fid) {
                    files[i].facts.imports.push(RawImport { specifier, kind, bindings, type_only, line });
                }
            }
        }
        {
            let mut st = self.conn.prepare("SELECT file_id, callee, line, caller, local FROM calls ORDER BY file_id, idx")?;
            let rows = st.query_map([], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, u32>(2)?, r.get::<_, Option<i64>>(3)?, r.get::<_, bool>(4)?))
            })?;
            for row in rows {
                let (fid, callee, line, caller, local) = row?;
                if let Some(&i) = position.get(&fid) {
                    files[i].facts.calls.push(RawCall { callee, line, caller: caller.map(|c| c as usize), local });
                }
            }
        }
        Ok(files)
    }

    fn file_ids(&self) -> Result<HashMap<String, i64>, IndexError> {
        let mut st = self.conn.prepare("SELECT path, id FROM files")?;
        let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?;
        Ok(rows.collect::<Result<HashMap<_, _>, _>>()?)
    }

    pub fn save_links(&mut self, resolved: &ResolvedProject) -> Result<(), IndexError> {
        let ids = self.file_ids()?;
        let tx = self.conn.transaction()?;
        {
            let mut st = tx.prepare("UPDATE imports SET resolved = ?1, resolved_path = ?2 WHERE file_id = ?3 AND idx = ?4")?;
            for imp in &resolved.imports {
                let Some(&fid) = ids.get(&imp.file) else { continue };
                let (kind, path) = match &imp.resolution {
                    Resolution::Internal(p) => ("internal", Some(p.as_str())),
                    Resolution::External => ("external", None),
                    Resolution::Unresolved => ("unresolved", None),
                };
                st.execute(params![kind, path, fid, imp.import as i64])?;
            }
            let mut st = tx.prepare("UPDATE calls SET confidence = ?1, target_file = ?2, target_symbol = ?3, candidates = ?4 WHERE file_id = ?5 AND idx = ?6")?;
            for link in &resolved.calls {
                let Some(&fid) = ids.get(&link.file) else { continue };
                let candidates: Vec<(&str, usize)> = link.candidates.iter().map(|c| (c.file.as_str(), c.symbol)).collect();
                let json = serde_json::to_string(&candidates).map_err(|e| IndexError::Store(e.to_string()))?;
                st.execute(params![
                    link.confidence.as_str(),
                    link.target.as_ref().map(|t| t.file.as_str()),
                    link.target.as_ref().map(|t| t.symbol as i64),
                    json,
                    fid,
                    link.call as i64
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// True when some import or call has not been resolved yet (a run was cancelled before the
    /// resolve step, or the index was just filled).
    pub fn has_unresolved_links(&self) -> Result<bool, IndexError> {
        Ok(self.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM calls WHERE confidence IS NULL) OR EXISTS(SELECT 1 FROM imports WHERE resolved IS NULL)",
            [],
            |r| r.get(0),
        )?)
    }

    pub fn load_links(&self) -> Result<ResolvedProject, IndexError> {
        let bad = |what: &str| IndexError::Store(format!("unreadable {what} in the index"));
        let mut out = ResolvedProject::default();
        {
            let mut st = self.conn.prepare(
                "SELECT f.path, i.idx, i.resolved, i.resolved_path FROM imports i JOIN files f ON f.id = i.file_id \
                 WHERE i.resolved IS NOT NULL ORDER BY f.id, i.idx",
            )?;
            let rows = st.query_map([], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?, r.get::<_, Option<String>>(3)?))
            })?;
            for row in rows {
                let (file, idx, kind, path) = row?;
                let resolution = match (kind.as_str(), path) {
                    ("internal", Some(p)) => Resolution::Internal(p),
                    ("external", _) => Resolution::External,
                    ("unresolved", _) => Resolution::Unresolved,
                    _ => return Err(bad("import resolution")),
                };
                out.imports.push(ImportResolution { file, import: idx as usize, resolution });
            }
        }
        {
            let mut st = self.conn.prepare(
                "SELECT f.path, c.idx, c.confidence, c.target_file, c.target_symbol, c.candidates FROM calls c \
                 JOIN files f ON f.id = c.file_id WHERE c.confidence IS NOT NULL ORDER BY f.id, c.idx",
            )?;
            let rows = st.query_map([], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?, r.get::<_, Option<String>>(3)?, r.get::<_, Option<i64>>(4)?, r.get::<_, Option<String>>(5)?))
            })?;
            for row in rows {
                let (file, idx, confidence, target_file, target_symbol, candidates) = row?;
                let confidence = Confidence::parse(&confidence).ok_or_else(|| bad("confidence"))?;
                let target = match (target_file, target_symbol) {
                    (Some(f), Some(s)) => Some(SymbolRef { file: f, symbol: s as usize }),
                    _ => None,
                };
                let pairs: Vec<(String, usize)> = match candidates {
                    Some(json) => serde_json::from_str(&json).map_err(|_| bad("candidates"))?,
                    None => Vec::new(),
                };
                let candidates = pairs.into_iter().map(|(file, symbol)| SymbolRef { file, symbol }).collect();
                out.calls.push(CallLink { file, call: idx as usize, target, candidates, confidence });
            }
        }
        Ok(out)
    }

    /// Symbols whose name contains `query` (case-insensitive, `%`/`_` taken literally): names that
    /// start with it first, then shorter names, then by path. Returns up to `limit` rows.
    pub fn find_symbols(&self, query: &str, limit: usize) -> Result<Vec<SymbolRow>, IndexError> {
        if query.is_empty() {
            return Ok(Vec::new());
        }
        // `%` and `_` are wildcards in LIKE; escape them so a query is taken literally.
        let escape = |s: &str| s.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_");
        let (contains, prefix) = (format!("%{}%", escape(query)), format!("{}%", escape(query)));
        let mut st = self.conn.prepare(
            "SELECT s.name, s.kind, f.path, s.start_line FROM symbols s JOIN files f ON f.id = s.file_id \
             WHERE s.name LIKE ?1 ESCAPE '\\' \
             ORDER BY (CASE WHEN s.name LIKE ?2 ESCAPE '\\' THEN 0 ELSE 1 END), length(s.name), f.path, s.start_line \
             LIMIT ?3",
        )?;
        let rows = st.query_map(params![contains, prefix, limit as i64], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, u32>(3)?))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (name, kind, rel_path, line) = row?;
            let kind = SymbolKind::parse(&kind).ok_or_else(|| IndexError::Store("unreadable symbol kind in the index".into()))?;
            out.push(SymbolRow { name, kind, rel_path, line });
        }
        Ok(out)
    }

    pub fn stats(&self) -> Result<IndexStats, IndexError> {
        let count = |sql: &str| -> Result<usize, IndexError> { Ok(self.conn.query_row(sql, [], |r| r.get::<_, i64>(0))? as usize) };
        Ok(IndexStats { files: count("SELECT COUNT(*) FROM files")?, symbols: count("SELECT COUNT(*) FROM symbols")? })
    }
}

/// A small stable hash (FNV-1a). `DefaultHasher` is not guaranteed to give the same value across
/// Rust versions, which would silently orphan every saved index after a toolchain update.
fn fnv1a(text: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.bytes() {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// `<app data>/index/<hash of the project root>.sqlite`: stable per project, never inside it.
pub fn db_path_for(app_data_dir: &Path, project_root: &Path) -> PathBuf {
    let canonical = project_root.canonicalize().unwrap_or_else(|_| project_root.to_path_buf());
    app_data_dir.join("index").join(format!("{:016x}.sqlite", fnv1a(&canonical.to_string_lossy())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::code_index::language::Language;
    use crate::code_index::typescript::TypeScriptLanguage;
    use std::fs;

    const SRC: &str = "import { b as c } from \"./b\";\nexport default function Main(x) { c(); x(); }\nfunction a() {}\nexport { a as api };\nexport class K { m() { this.m(); } }\n";

    fn facts(src: &str) -> FileFacts {
        TypeScriptLanguage.parse(src, Path::new("a.ts")).unwrap()
    }
    fn open(t: &tempfile::TempDir) -> Store {
        Store::open(&t.path().join("idx").join("p.sqlite")).unwrap()
    }

    #[test]
    fn roundtrip_of_all_fact_kinds() {
        let t = tempfile::tempdir().unwrap();
        let mut s = open(&t);
        let f = facts(SRC);
        s.replace_file("a.ts", 11, 22, &f).unwrap();
        let loaded = s.load_all().unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].rel_path, "a.ts");
        assert_eq!(loaded[0].facts, f);
    }

    #[test]
    fn replace_file_replaces_previous_rows() {
        let t = tempfile::tempdir().unwrap();
        let mut s = open(&t);
        s.replace_file("a.ts", 1, 1, &facts(SRC)).unwrap();
        s.replace_file("a.ts", 2, 1, &facts("function only() {}\n")).unwrap();
        assert_eq!(s.stats().unwrap(), IndexStats { files: 1, symbols: 1 });
        assert_eq!(s.load_all().unwrap()[0].facts.symbols[0].name, "only");
    }

    #[test]
    fn remove_file_drops_its_rows() {
        let t = tempfile::tempdir().unwrap();
        let mut s = open(&t);
        s.replace_file("a.ts", 1, 1, &facts(SRC)).unwrap();
        s.remove_file("a.ts").unwrap();
        assert_eq!(s.stats().unwrap(), IndexStats { files: 0, symbols: 0 });
        s.remove_file("never-there.ts").unwrap();
    }

    #[test]
    fn remove_prefix_removes_a_directory_but_not_a_sibling_with_the_same_prefix() {
        let t = tempfile::tempdir().unwrap();
        let mut s = open(&t);
        for p in ["src/a.ts", "src/deep/b.ts", "src2/c.ts", "src.ts"] {
            s.replace_file(p, 1, 1, &facts("function f() {}\n")).unwrap();
        }
        assert_eq!(s.remove_prefix("src").unwrap(), 2);
        let mut left: Vec<_> = s.file_meta().unwrap().into_keys().collect();
        left.sort();
        assert_eq!(left, ["src.ts", "src2/c.ts"]);
    }

    #[test]
    fn file_meta_reports_mtime_and_size() {
        let t = tempfile::tempdir().unwrap();
        let mut s = open(&t);
        s.replace_file("a.ts", 123, 456, &facts("const a = 1;\n")).unwrap();
        assert_eq!(s.file_meta().unwrap()["a.ts"], (123, 456));
    }

    #[test]
    fn links_roundtrip_through_the_database() {
        let t = tempfile::tempdir().unwrap();
        let mut s = open(&t);
        let b = facts("export function b() {}\n");
        let a = facts("import { b } from \"./b\";\nfunction run() { b(); other(); }\nexport function other() {}\n");
        s.replace_file("a.ts", 1, 1, &a).unwrap();
        s.replace_file("b.ts", 1, 1, &b).unwrap();
        let files = s.load_all().unwrap();
        let resolved = resolve_project_with(Path::new("/p"), &files, &|_| Default::default(), &|p| p == "b.ts" || p == "a.ts");
        assert!(resolved.calls.iter().any(|c| c.confidence == Confidence::ViaImport));
        s.save_links(&resolved).unwrap();
        drop(s);
        let reopened = open(&t);
        assert_eq!(reopened.load_links().unwrap(), resolved);
    }

    #[test]
    fn replacing_a_file_drops_other_files_links_into_it_until_the_next_resolve() {
        // Re-parsing b.ts renumbers its symbols; a saved link "a.ts calls b.ts symbol 0" would
        // otherwise point at whatever symbol 0 is now, shown as certain, until resolve runs.
        let t = tempfile::tempdir().unwrap();
        let mut s = open(&t);
        let a = facts("import { b } from \"./b\";\nb();\nsave();\n");
        s.replace_file("a.ts", 1, 1, &a).unwrap();
        s.replace_file("b.ts", 1, 1, &facts("export function b() {}\nexport function save() {}\n")).unwrap();
        s.replace_file("c.ts", 1, 1, &facts("export function save() {}\n")).unwrap();
        let files = s.load_all().unwrap();
        let resolved = resolve_project_with(Path::new("/p"), &files, &|_| Default::default(), &|p| ["a.ts", "b.ts", "c.ts"].contains(&p));
        assert!(resolved.calls.iter().any(|c| c.confidence == Confidence::ViaImport));
        assert!(resolved.calls.iter().any(|c| c.confidence == Confidence::ByName));
        s.save_links(&resolved).unwrap();

        s.replace_file("b.ts", 2, 2, &facts("export function inserted() {}\nexport function b() {}\n")).unwrap();
        let links = s.load_links().unwrap();
        let into_b = |c: &CallLink| {
            c.target.as_ref().is_some_and(|t| t.file == "b.ts") || c.candidates.iter().any(|r| r.file == "b.ts")
        };
        assert!(!links.calls.iter().any(into_b), "stale links into b.ts: {:?}", links.calls);
        assert!(s.has_unresolved_links().unwrap(), "the next run re-resolves them");
    }

    #[test]
    fn data_survives_reopening() {
        let t = tempfile::tempdir().unwrap();
        {
            let mut s = open(&t);
            s.replace_file("a.ts", 1, 1, &facts(SRC)).unwrap();
        }
        assert_eq!(open(&t).file_meta().unwrap().len(), 1);
    }

    #[test]
    fn newer_schema_version_rebuilds_the_database() {
        let t = tempfile::tempdir().unwrap();
        let db = t.path().join("p.sqlite");
        {
            let c = Connection::open(&db).unwrap();
            c.execute_batch("CREATE TABLE files(x); PRAGMA user_version = 99;").unwrap();
        }
        let s = Store::open(&db).unwrap();
        assert_eq!(s.stats().unwrap(), IndexStats { files: 0, symbols: 0 });
    }

    #[test]
    fn corrupt_database_file_is_rebuilt() {
        let t = tempfile::tempdir().unwrap();
        let db = t.path().join("p.sqlite");
        fs::write(&db, "this is not a sqlite database".repeat(200)).unwrap();
        let mut s = Store::open(&db).unwrap();
        s.replace_file("a.ts", 1, 1, &facts("const a = 1;\n")).unwrap();
        assert_eq!(s.stats().unwrap().files, 1);
    }

    #[test]
    fn db_path_differs_per_project_is_stable_and_lives_in_the_app_data_dir() {
        let t = tempfile::tempdir().unwrap();
        let (a, b) = (t.path().join("a"), t.path().join("b"));
        fs::create_dir_all(&a).unwrap();
        fs::create_dir_all(&b).unwrap();
        let app = t.path().join("appdata");
        assert_ne!(db_path_for(&app, &a), db_path_for(&app, &b));
        assert_eq!(db_path_for(&app, &a), db_path_for(&app, &a));
        assert!(db_path_for(&app, &a).starts_with(app.join("index")));
        assert!(!db_path_for(&app, &a).starts_with(&a), "never inside the project");
    }

    #[test]
    fn an_unusable_location_is_an_error_not_a_panic() {
        let t = tempfile::tempdir().unwrap();
        let blocker = t.path().join("file");
        fs::write(&blocker, "x").unwrap();
        assert!(Store::open(&blocker.join("sub").join("p.sqlite")).is_err());
    }

    #[test]
    fn a_query_on_a_half_created_index_does_not_delete_it() {
        // The indexer has created some tables but not yet set user_version when a search arrives.
        let t = tempfile::tempdir().unwrap();
        let db = t.path().join("p.sqlite");
        {
            let c = Connection::open(&db).unwrap();
            c.execute_batch("CREATE TABLE files(id INTEGER PRIMARY KEY, path TEXT);").unwrap();
        }
        assert!(Store::open_for_query(&db).unwrap().is_none(), "not ready yet");
        let c = Connection::open(&db).unwrap();
        let tables: i64 = c.query_row("SELECT count(*) FROM sqlite_master WHERE name = 'files'", [], |r| r.get(0)).unwrap();
        assert_eq!(tables, 1, "the writer's tables are untouched");
    }

    #[test]
    fn a_query_never_creates_rebuilds_or_migrates() {
        let t = tempfile::tempdir().unwrap();
        let db = t.path().join("p.sqlite");
        assert!(Store::open_for_query(&db).unwrap().is_none(), "missing file: nothing indexed yet");
        assert!(!db.exists(), "a query does not create the file");
        {
            let c = Connection::open(&db).unwrap();
            c.execute_batch("CREATE TABLE files(x); PRAGMA user_version = 99;").unwrap();
        }
        assert!(Store::open_for_query(&db).unwrap().is_none());
        let c = Connection::open(&db).unwrap();
        assert_eq!(c.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0)).unwrap(), 99, "left for the indexer to rebuild");
    }

    #[test]
    fn a_query_reads_a_ready_index() {
        let t = tempfile::tempdir().unwrap();
        let db = t.path().join("p.sqlite");
        Store::open(&db).unwrap().replace_file("a.ts", 1, 1, &facts("const a = 1;\n")).unwrap();
        assert_eq!(Store::open_for_query(&db).unwrap().unwrap().stats().unwrap().files, 1);
    }
}
