use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::UNIX_EPOCH;

use ignore::gitignore::{Gitignore, GitignoreBuilder};
use ignore::WalkBuilder;

use super::language::{language_for_path, IndexError};
use super::resolve::resolve_project;
use super::store::Store;

/// Files bigger than this are not indexed (minified bundles, generated code).
pub const MAX_FILE_BYTES: u64 = 1_000_000;
/// Folders never indexed, whatever .gitignore says.
pub const SKIP_DIRS: [&str; 7] = ["node_modules", ".git", "dist", ".next", "target", "build", "coverage"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    pub done: usize,
    pub total: usize,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct IndexReport {
    pub parsed: usize,
    pub skipped_unchanged: usize,
    pub removed: usize,
    pub failed: usize,
    /// Binary, non-UTF-8 or vanished files.
    pub skipped_unreadable: usize,
}

struct Scanned {
    rel: String,
    abs: PathBuf,
    mtime_ms: i64,
    size: i64,
}

fn mtime_ms(meta: &fs::Metadata) -> i64 {
    meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_millis() as i64).unwrap_or(0)
}

fn rel_string(rel: &Path) -> String {
    rel.to_string_lossy().replace('\\', "/")
}

fn is_skipped_component(name: &str) -> bool {
    SKIP_DIRS.contains(&name) || name.starts_with('.')
}

/// Every indexable file under `start` (a folder inside `root`), as project-relative paths.
/// Honors .gitignore, skips hidden and known-heavy folders, and never follows symlinks, so a
/// link pointing outside the project (or back at itself) cannot leak files or loop.
/// One walker configuration for indexing and searching, so both agree on what is "in the project":
/// honors .gitignore (even outside a git repo), skips hidden and known-heavy folders, and never
/// follows symlinks (a link pointing outside the project, or back at itself, cannot leak or loop).
pub(crate) fn project_walker(start: &Path) -> WalkBuilder {
    let mut builder = WalkBuilder::new(start);
    builder
        .follow_links(false)
        .require_git(false)
        .git_global(false)
        .hidden(true)
        .filter_entry(|e| {
            let is_dir = e.file_type().is_some_and(|t| t.is_dir());
            !(is_dir && SKIP_DIRS.contains(&e.file_name().to_string_lossy().as_ref()))
        });
    builder
}

fn scan_from(root: &Path, start: &Path) -> Vec<Scanned> {
    let builder = project_walker(start);
    let mut out = Vec::new();
    for entry in builder.build().flatten() {
        // LEARN: `file_type()` here does not follow symlinks, so a symlink is "not a file" and is skipped.
        if !entry.file_type().is_some_and(|t| t.is_file()) {
            continue;
        }
        let path = entry.path();
        if language_for_path(path).is_none() {
            continue;
        }
        let Ok(meta) = entry.metadata() else { continue };
        if meta.len() > MAX_FILE_BYTES {
            continue;
        }
        let Ok(rel) = path.strip_prefix(root) else { continue };
        out.push(Scanned { rel: rel_string(rel), abs: path.to_path_buf(), mtime_ms: mtime_ms(&meta), size: meta.len() as i64 });
    }
    out
}

/// The file's text, or `None` when it should simply be skipped: vanished, binary, or not UTF-8.
fn read_source(path: &Path) -> Result<Option<String>, IndexError> {
    match fs::read(path) {
        Ok(bytes) => {
            if bytes.iter().take(8000).any(|&b| b == 0) {
                return Ok(None);
            }
            Ok(String::from_utf8(bytes).ok())
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// Parses one scanned file into the store. Returns false if it was skipped as unreadable.
fn index_file(store: &mut Store, s: &Scanned, report: &mut IndexReport) -> Result<(), IndexError> {
    let Some(lang) = language_for_path(&s.abs) else { return Ok(()) };
    match read_source(&s.abs) {
        Ok(Some(source)) => match lang.parse(&source, &s.abs) {
            Ok(facts) => {
                store.replace_file(&s.rel, s.mtime_ms, s.size, &facts)?;
                report.parsed += 1;
            }
            Err(_) => report.failed += 1,
        },
        Ok(None) => {
            // no longer readable as text: forget any older version of it
            store.remove_file(&s.rel)?;
            report.skipped_unreadable += 1;
        }
        Err(_) => report.failed += 1,
    }
    Ok(())
}

/// True if some folder between `root` and `rel` (not counting `rel` itself) is a symlink or not a
/// folder. A path through such a link really points somewhere else, maybe outside the project.
/// A missing folder is not a symlink, so a deleted path can still be removed from the index.
// LEARN: `symlink_metadata` is like `lstat`: it describes the link itself instead of following it.
fn goes_through_a_link(root: &Path, rel: &Path) -> bool {
    let mut at = root.to_path_buf();
    let mut parts: Vec<_> = rel.components().collect();
    parts.pop();
    for part in parts {
        at.push(part);
        match fs::symlink_metadata(&at) {
            Ok(m) if m.is_dir() => {}
            Ok(_) => return true,
            Err(_) => return false,
        }
    }
    false
}

/// `rel` is a real file inside `root`: no symlink anywhere on the way, the file included.
fn is_project_file(root: &Path, rel: &str) -> bool {
    let rel = Path::new(rel);
    if rel.components().any(|c| !matches!(c, std::path::Component::Normal(_))) || goes_through_a_link(root, rel) {
        return false;
    }
    fs::symlink_metadata(root.join(rel)).is_ok_and(|m| m.is_file())
}

fn resolve_and_save(root: &Path, store: &mut Store) -> Result<(), IndexError> {
    let files = store.load_all()?;
    let known: HashSet<&str> = files.iter().map(|f| f.rel_path.as_str()).collect();
    // an import of a .css or .json file is internal too, so fall back to the disk
    let exists = |rel: &str| known.contains(rel) || is_project_file(root, rel);
    let resolved = resolve_project(root, &files, &exists);
    store.save_links(&resolved)
}

/// Indexes the project: parses new and changed files, forgets deleted ones, re-resolves links.
pub fn index_project(
    root: &Path,
    store: &mut Store,
    cancel: &AtomicBool,
    progress: &mut dyn FnMut(Progress),
) -> Result<IndexReport, IndexError> {
    let root = root.canonicalize()?;
    if cancel.load(Ordering::Relaxed) {
        return Err(IndexError::Cancelled);
    }
    let scanned = scan_from(&root, &root);
    let known = store.file_meta()?;
    let present: HashSet<&str> = scanned.iter().map(|s| s.rel.as_str()).collect();

    let mut report = IndexReport::default();
    for gone in known.keys().filter(|p| !present.contains(p.as_str())) {
        store.remove_file(gone)?;
        report.removed += 1;
    }
    let to_parse: Vec<&Scanned> = scanned.iter().filter(|s| known.get(&s.rel) != Some(&(s.mtime_ms, s.size))).collect();
    report.skipped_unchanged = scanned.len() - to_parse.len();

    let total = to_parse.len();
    progress(Progress { done: 0, total });
    for (i, s) in to_parse.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return Err(IndexError::Cancelled);
        }
        index_file(store, s, &mut report)?;
        progress(Progress { done: i + 1, total });
    }
    if report.parsed > 0 || report.removed > 0 || store.has_unresolved_links()? {
        resolve_and_save(&root, store)?;
    }
    Ok(report)
}

fn root_gitignore(root: &Path) -> Gitignore {
    let mut b = GitignoreBuilder::new(root);
    let _ = b.add(root.join(".gitignore"));
    b.build().unwrap_or_else(|_| Gitignore::empty())
}

/// Re-indexes just these paths (from the file watcher): changed or new files are parsed,
/// missing ones (and directories) are removed. Paths outside the root or in skipped folders are ignored.
pub fn index_paths(root: &Path, store: &mut Store, paths: &[PathBuf]) -> Result<IndexReport, IndexError> {
    let root = root.canonicalize()?;
    let ignore = root_gitignore(&root);
    let mut report = IndexReport::default();
    let mut changed = false;
    for path in paths {
        let Ok(rel_path) = path.strip_prefix(&root) else { continue };
        // the watcher may report paths through a symlinked folder that leads outside the project
        if goes_through_a_link(&root, rel_path) {
            continue;
        }
        let parts: Vec<String> = rel_path.components().map(|c| c.as_os_str().to_string_lossy().to_string()).collect();
        if parts.is_empty() || parts.iter().any(|p| is_skipped_component(p)) {
            continue;
        }
        let rel = parts.join("/");
        let meta = fs::symlink_metadata(path);
        let is_dir = meta.as_ref().is_ok_and(|m| m.is_dir());
        if ignore.matched_path_or_any_parents(path, is_dir).is_ignore() {
            continue;
        }
        match meta {
            Ok(m) if m.is_file() => {
                if language_for_path(path).is_none() || m.len() > MAX_FILE_BYTES {
                    continue;
                }
                let scanned = Scanned { rel, abs: path.clone(), mtime_ms: mtime_ms(&m), size: m.len() as i64 };
                index_file(store, &scanned, &mut report)?;
                changed = true;
            }
            Ok(m) if m.is_dir() => {
                // a new or moved folder: its files may arrive without events of their own
                let known = store.file_meta()?;
                for s in scan_from(&root, path) {
                    if known.get(&s.rel) != Some(&(s.mtime_ms, s.size)) {
                        index_file(store, &s, &mut report)?;
                        changed = true;
                    }
                }
            }
            Ok(_) => {} // a symlink or special file
            Err(_) => {
                // gone: a file, or a whole folder
                let before = store.file_meta()?.len();
                store.remove_file(&rel)?;
                store.remove_prefix(&rel)?;
                let removed = before - store.file_meta()?.len();
                if removed > 0 {
                    report.removed += removed;
                    changed = true;
                }
            }
        }
    }
    if changed {
        resolve_and_save(&root, store)?;
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::code_index::store::Store;
    use std::fs;
    use std::sync::atomic::Ordering;
    use std::time::{Duration, SystemTime};

    fn write(root: &Path, rel: &str, content: &str) {
        let p = root.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, content).unwrap();
    }
    fn touch(root: &Path, rel: &str) {
        let f = fs::OpenOptions::new().write(true).open(root.join(rel)).unwrap();
        f.set_modified(SystemTime::now() + Duration::from_secs(30)).unwrap();
    }
    fn store(dir: &tempfile::TempDir) -> Store {
        Store::open(&dir.path().join("db").join("p.sqlite")).unwrap()
    }
    fn run(root: &Path, s: &mut Store) -> IndexReport {
        index_project(root, s, &AtomicBool::new(false), &mut |_| {}).unwrap()
    }
    fn names(s: &Store) -> Vec<String> {
        let mut v: Vec<_> = s.file_meta().unwrap().into_keys().collect();
        v.sort();
        v
    }

    #[test]
    fn first_run_indexes_all_supported_files() {
        let (p, d) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        write(p.path(), "a.ts", "export function a() {}\n");
        write(p.path(), "src/b.tsx", "export function B() { return <div />; }\n");
        write(p.path(), "c.js", "function c() {}\n");
        write(p.path(), "README.md", "# not indexed\n");
        let mut s = store(&d);
        let r = run(p.path(), &mut s);
        assert_eq!((r.parsed, r.failed), (3, 0));
        assert_eq!(names(&s), ["a.ts", "c.js", "src/b.tsx"]);
        assert_eq!(s.stats().unwrap().symbols, 3);
    }

    #[test]
    fn second_run_parses_nothing_when_unchanged() {
        let (p, d) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        write(p.path(), "a.ts", "export function a() {}\n");
        let mut s = store(&d);
        run(p.path(), &mut s);
        let r = run(p.path(), &mut s);
        assert_eq!((r.parsed, r.skipped_unchanged, r.removed), (0, 1, 0));
    }

    #[test]
    fn changed_file_is_reparsed_and_its_symbols_replaced() {
        let (p, d) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        write(p.path(), "a.ts", "export function old() {}\n");
        let mut s = store(&d);
        run(p.path(), &mut s);
        write(p.path(), "a.ts", "export function fresh() {}\nexport function more() {}\n");
        touch(p.path(), "a.ts");
        let r = run(p.path(), &mut s);
        assert_eq!(r.parsed, 1);
        let names: Vec<_> = s.load_all().unwrap()[0].facts.symbols.iter().map(|x| x.name.clone()).collect();
        assert_eq!(names, ["fresh", "more"]);
    }

    #[test]
    fn deleted_file_is_removed_with_its_symbols_and_links() {
        let (p, d) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        write(p.path(), "a.ts", "import { b } from \"./b\";\nfunction run() { b(); }\n");
        write(p.path(), "b.ts", "export function b() {}\n");
        let mut s = store(&d);
        run(p.path(), &mut s);
        fs::remove_file(p.path().join("b.ts")).unwrap();
        let r = run(p.path(), &mut s);
        assert_eq!(r.removed, 1);
        assert_eq!(names(&s), ["a.ts"]);
        let links = s.load_links().unwrap();
        assert!(links.calls.iter().all(|c| c.target.as_ref().map_or(true, |t| t.file != "b.ts")), "no link may point at a deleted file");
    }

    #[test]
    fn added_file_is_indexed() {
        let (p, d) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        write(p.path(), "a.ts", "const a = 1;\n");
        let mut s = store(&d);
        run(p.path(), &mut s);
        write(p.path(), "new.ts", "export function n() {}\n");
        assert_eq!(run(p.path(), &mut s).parsed, 1);
        assert_eq!(names(&s), ["a.ts", "new.ts"]);
    }

    #[test]
    fn links_are_resolved_and_saved_after_a_run() {
        let (p, d) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        write(p.path(), "a.ts", "import { b } from \"./b\";\nfunction run() { b(); }\n");
        write(p.path(), "b.ts", "export function b() {}\n");
        let mut s = store(&d);
        run(p.path(), &mut s);
        let links = s.load_links().unwrap();
        assert!(links.calls.iter().any(|c| c.file == "a.ts" && c.confidence == crate::code_index::Confidence::ViaImport));
    }

    #[test]
    fn gitignored_and_node_modules_files_are_skipped() {
        let (p, d) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        write(p.path(), ".gitignore", "ignored.ts\ngen/\n");
        write(p.path(), "keep.ts", "const a = 1;\n");
        write(p.path(), "ignored.ts", "const b = 1;\n");
        write(p.path(), "gen/x.ts", "const c = 1;\n");
        write(p.path(), "node_modules/pkg/index.ts", "const d = 1;\n");
        write(p.path(), "dist/out.js", "const e = 1;\n");
        write(p.path(), ".hidden/h.ts", "const f = 1;\n");
        let mut s = store(&d);
        run(p.path(), &mut s);
        assert_eq!(names(&s), ["keep.ts"]);
    }

    #[test]
    fn oversized_binary_and_non_utf8_files_are_skipped_without_error() {
        let (p, d) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        write(p.path(), "ok.ts", "const a = 1;\n");
        write(p.path(), "big.ts", &"// filler line\n".repeat(80_000));
        fs::write(p.path().join("bin.ts"), b"const a = 1;\0\0\0 binary").unwrap();
        fs::write(p.path().join("latin1.ts"), [0x63u8, 0x6f, 0x6e, 0x73, 0x74, 0x20, 0xff, 0xfe]).unwrap();
        let mut s = store(&d);
        let r = run(p.path(), &mut s);
        assert_eq!(names(&s), ["ok.ts"]);
        assert_eq!((r.parsed, r.failed), (1, 0));
        assert!(r.skipped_unreadable >= 2);
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_pointing_outside_are_not_followed_or_indexed() {
        let (p, d, outside) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        write(outside.path(), "secret.ts", "export function leaked() {}\n");
        write(p.path(), "in.ts", "const a = 1;\n");
        std::os::unix::fs::symlink(outside.path().join("secret.ts"), p.path().join("link.ts")).unwrap();
        std::os::unix::fs::symlink(outside.path(), p.path().join("linkdir")).unwrap();
        let mut s = store(&d);
        run(p.path(), &mut s);
        assert_eq!(names(&s), ["in.ts"]);
    }

    #[cfg(unix)]
    #[test]
    fn symlink_loop_terminates() {
        let (p, d) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        write(p.path(), "a.ts", "const a = 1;\n");
        std::os::unix::fs::symlink(p.path(), p.path().join("loop")).unwrap();
        let mut s = store(&d);
        run(p.path(), &mut s);
        assert_eq!(names(&s), ["a.ts"]);
    }

    #[test]
    fn cancel_flag_stops_the_run_and_leaves_a_consistent_store() {
        let (p, d) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        for i in 0..200 {
            write(p.path(), &format!("f{i}.ts"), &format!("export function f{i}() {{}}\n"));
        }
        let mut s = store(&d);
        let cancel = AtomicBool::new(false);
        let result = index_project(p.path(), &mut s, &cancel, &mut |pr| {
            if pr.done >= 20 {
                cancel.store(true, Ordering::Relaxed);
            }
        });
        assert!(matches!(result, Err(IndexError::Cancelled)));
        let partial = s.stats().unwrap().files;
        assert!((20..200).contains(&partial), "partial = {partial}");
        drop(s);
        // a later run finishes the job from where it stopped
        let mut s = store(&d);
        let r = run(p.path(), &mut s);
        assert_eq!(r.parsed + partial, 200);
        assert_eq!(s.stats().unwrap().files, 200);
    }

    #[test]
    fn progress_reports_done_and_total() {
        let (p, d) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        for i in 0..5 {
            write(p.path(), &format!("f{i}.ts"), "const a = 1;\n");
        }
        let mut s = store(&d);
        let mut seen = Vec::new();
        index_project(p.path(), &mut s, &AtomicBool::new(false), &mut |pr| seen.push(pr)).unwrap();
        assert_eq!(seen.last(), Some(&Progress { done: 5, total: 5 }));
    }

    #[test]
    fn a_file_that_vanishes_before_it_is_read_is_not_an_error() {
        let d = tempfile::tempdir().unwrap();
        let mut s = store(&d);
        let p = tempfile::tempdir().unwrap();
        write(p.path(), "a.ts", "const a = 1;\n");
        // index_paths is handed a path that no longer exists (deleted between event and handling)
        let r = index_paths(p.path(), &mut s, &[p.path().join("gone.ts")]).unwrap();
        assert_eq!((r.parsed, r.failed), (0, 0));
    }

    #[test]
    fn deeply_nested_source_is_indexed_without_crashing() {
        let (p, d) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        write(p.path(), "deep.ts", &format!("const x = {}1{};\n", "(".repeat(5000), ")".repeat(5000)));
        let mut s = store(&d);
        assert_eq!(run(p.path(), &mut s).failed, 0);
    }

    #[test]
    fn index_paths_updates_changed_new_and_removed_files() {
        let (p, d) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        write(p.path(), "a.ts", "export function a() {}\n");
        write(p.path(), "dir/b.ts", "export function b() {}\n");
        let mut s = store(&d);
        run(p.path(), &mut s);
        let root = p.path().canonicalize().unwrap();
        write(p.path(), "a.ts", "export function a2() {}\n");
        touch(p.path(), "a.ts");
        write(p.path(), "c.ts", "export function c() {}\n");
        fs::remove_dir_all(p.path().join("dir")).unwrap();
        index_paths(&root, &mut s, &[root.join("a.ts"), root.join("c.ts"), root.join("dir")]).unwrap();
        assert_eq!(names(&s), ["a.ts", "c.ts"]);
        let a = s.load_all().unwrap().into_iter().find(|f| f.rel_path == "a.ts").unwrap();
        assert_eq!(a.facts.symbols[0].name, "a2");
    }

    #[test]
    fn index_paths_ignores_outside_hidden_and_skipped_paths() {
        let (p, d, other) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        write(other.path(), "x.ts", "const a = 1;\n");
        write(p.path(), "node_modules/m/i.ts", "const a = 1;\n");
        write(p.path(), ".git/hooks/h.ts", "const a = 1;\n");
        let mut s = store(&d);
        let root = p.path().canonicalize().unwrap();
        index_paths(&root, &mut s, &[other.path().join("x.ts"), root.join("node_modules/m/i.ts"), root.join(".git/hooks/h.ts")]).unwrap();
        assert!(names(&s).is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn index_paths_never_follows_a_symlinked_folder_outside_the_project() {
        // A recursive watch on Linux follows symlinked folders, so events arrive as
        // root/linkdir/secret.ts for a file that really lives outside the project.
        let (p, d, outside) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        write(outside.path(), "secret.ts", "export function leaked() {}\n");
        write(outside.path(), "sub/deeper.ts", "export function leaked2() {}\n");
        let root = p.path().canonicalize().unwrap();
        std::os::unix::fs::symlink(outside.path(), root.join("linkdir")).unwrap();
        let mut s = store(&d);
        index_paths(
            &root,
            &mut s,
            &[root.join("linkdir/secret.ts"), root.join("linkdir/sub"), root.join("linkdir/sub/deeper.ts")],
        )
        .unwrap();
        assert!(names(&s).is_empty(), "indexed {:?}", names(&s));
    }

    #[cfg(unix)]
    #[test]
    fn index_paths_still_indexes_real_nested_folders() {
        let (p, d) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        write(p.path(), "src/deep/x.ts", "export function x() {}\n");
        let root = p.path().canonicalize().unwrap();
        let mut s = store(&d);
        index_paths(&root, &mut s, &[root.join("src/deep/x.ts")]).unwrap();
        assert_eq!(names(&s), ["src/deep/x.ts"]);
    }

    /// Measurement, not a unit test: `NJCODE_CORPUS=/path/to/repo cargo test corpus_index -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn corpus_index_timing() {
        let Ok(root) = std::env::var("NJCODE_CORPUS") else { return };
        let root = PathBuf::from(root);
        let d = tempfile::tempdir().unwrap();
        let db = d.path().join("db").join("p.sqlite");
        let mut s = Store::open(&db).unwrap();
        let cold_start = std::time::Instant::now();
        let cold = index_project(&root, &mut s, &AtomicBool::new(false), &mut |_| {}).unwrap();
        let cold_time = cold_start.elapsed();
        let stats = s.stats().unwrap();
        let again_start = std::time::Instant::now();
        let again = index_project(&root, &mut s, &AtomicBool::new(false), &mut |_| {}).unwrap();
        let again_time = again_start.elapsed();
        // one file changes: the watcher path
        let victim = s.file_meta().unwrap().into_keys().next().unwrap();
        let canonical = root.canonicalize().unwrap();
        let one_start = std::time::Instant::now();
        let one = index_paths(&canonical, &mut s, &[canonical.join(&victim)]).unwrap();
        let one_time = one_start.elapsed();
        let size = std::fs::metadata(&db).unwrap().len();
        println!("cold run: {cold:?} in {cold_time:?}");
        println!("index: {} files, {} symbols, database {:.1} MB", stats.files, stats.symbols, size as f64 / 1e6);
        println!("second run (nothing changed): {again:?} in {again_time:?}");
        println!("one file re-indexed ({victim}): {one:?} in {one_time:?}");
    }
}
