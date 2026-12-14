use std::collections::{HashMap, HashSet};
use std::path::Path;

use super::model::*;
use super::tsconfig::{load_tsconfig, normalize_path, TsConfig};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolution {
    /// A file inside the project (its project-relative path, `/`-separated). It may not be an
    /// indexed code file (a `.css` or `.json` import is internal too).
    Internal(String),
    /// A package or a Node built-in.
    External,
    /// Looks internal (relative, or matches an alias) but no file was found.
    Unresolved,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SymbolRef {
    pub file: String,
    pub symbol: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Confidence {
    /// Declared in the same file.
    SameFile,
    /// Reached through an import (aliases and barrel re-exports included).
    ViaImport,
    /// No import or declaration explains it; one or more symbols elsewhere share the name. The
    /// candidates are listed and none is claimed to be the target.
    ByName,
    /// The callee comes from an external package (no symbol in this project).
    External,
    Unresolved,
}

impl Confidence {
    pub fn as_str(self) -> &'static str {
        match self {
            Confidence::SameFile => "same_file",
            Confidence::ViaImport => "via_import",
            Confidence::ByName => "by_name",
            Confidence::External => "external",
            Confidence::Unresolved => "unresolved",
        }
    }
    pub fn parse(s: &str) -> Option<Confidence> {
        Some(match s {
            "same_file" => Confidence::SameFile,
            "via_import" => Confidence::ViaImport,
            "by_name" => Confidence::ByName,
            "external" => Confidence::External,
            "unresolved" => Confidence::Unresolved,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallLink {
    pub file: String,
    /// Index into that file's `FileFacts.calls`.
    pub call: usize,
    pub target: Option<SymbolRef>,
    pub candidates: Vec<SymbolRef>,
    pub confidence: Confidence,
}

#[derive(Debug, Clone)]
pub struct IndexedFile {
    pub rel_path: String,
    pub facts: FileFacts,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportResolution {
    pub file: String,
    /// Index into that file's `FileFacts.imports`.
    pub import: usize,
    pub resolution: Resolution,
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct ResolvedProject {
    pub imports: Vec<ImportResolution>,
    pub calls: Vec<CallLink>,
}

/// More same-named candidates than this is "too ambiguous to say" rather than a list of guesses.
const MAX_CANDIDATES: usize = 10;

/// JavaScript and DOM globals: a call like `console.log()` or `fetch()` is never a call into the
/// project, even if the project also has a function called `log` or `fetch`.
const GLOBALS: &[&str] = &[
    "console", "Math", "JSON", "Object", "Array", "Promise", "String", "Number", "Boolean", "Date", "Symbol", "Map",
    "Set", "WeakMap", "WeakSet", "Reflect", "Error", "RegExp", "Intl", "URL", "URLSearchParams", "window", "document",
    "process", "Buffer", "localStorage", "sessionStorage", "navigator", "location", "globalThis", "fetch",
    "setTimeout", "setInterval", "clearTimeout", "clearInterval", "parseInt", "parseFloat", "isNaN", "isFinite",
    "encodeURIComponent", "decodeURIComponent", "encodeURI", "decodeURI", "structuredClone", "queueMicrotask",
    "requestAnimationFrame", "alert", "confirm",
];

fn is_relative(spec: &str) -> bool {
    spec == "." || spec == ".." || spec.starts_with("./") || spec.starts_with("../")
}

fn parent_dir(file: &str) -> &str {
    file.rsplit_once('/').map(|(d, _)| d).unwrap_or("")
}

/// Joins a project-relative directory with a relative specifier; `None` if it climbs out of the
/// project.
fn join_rel(dir: &str, spec: &str) -> Option<String> {
    let mut parts: Vec<&str> = if dir.is_empty() { Vec::new() } else { dir.split('/').collect() };
    for seg in spec.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop()?; // popping an empty list means the path escapes the root
            }
            s => parts.push(s),
        }
    }
    Some(parts.join("/"))
}

/// The files an extension-less (or `.js`-for-`.ts`) import could mean, in priority order.
fn candidates(base: &str) -> Vec<String> {
    let mut v = vec![base.to_string()];
    if let Some((stem, ext)) = base.rsplit_once('.') {
        let mapped: &[&str] = match ext {
            "js" => &["ts", "tsx"],
            "jsx" => &["tsx"],
            "mjs" => &["mts"],
            "cjs" => &["cts"],
            _ => &[],
        };
        v.extend(mapped.iter().map(|e| format!("{stem}.{e}")));
    }
    let exts = ["ts", "tsx", "js", "jsx"];
    v.extend(exts.iter().map(|e| format!("{base}.{e}")));
    let index = |e: &str| if base.is_empty() { format!("index.{e}") } else { format!("{base}/index.{e}") };
    v.extend(exts.iter().map(|e| index(e)));
    v
}

fn first_existing(base: &str, exists: &dyn Fn(&str) -> bool) -> Option<String> {
    candidates(base).into_iter().find(|c| !c.is_empty() && exists(c))
}

/// `@/*` matches `@/lib/x` with the capture `lib/x`. The longest literal prefix wins, as in TypeScript.
fn match_pattern<'a>(pattern: &str, spec: &'a str) -> Option<(usize, &'a str)> {
    match pattern.split_once('*') {
        None => (pattern == spec).then_some((usize::MAX, "")),
        Some((pre, suf)) => (spec.len() >= pre.len() + suf.len() && spec.starts_with(pre) && spec.ends_with(suf))
            .then(|| (pre.len(), &spec[pre.len()..spec.len() - suf.len()])),
    }
}

fn to_project_rel(project_root: &Path, abs: &Path) -> Option<String> {
    abs.strip_prefix(project_root).ok().map(|p| p.to_string_lossy().replace('\\', "/"))
}

/// Resolves one import specifier. `exists(rel_path)` answers "is there a file at this
/// project-relative path?".
pub fn resolve_specifier(
    cfg: &TsConfig,
    project_root: &Path,
    from_file: &str,
    specifier: &str,
    exists: &dyn Fn(&str) -> bool,
) -> Resolution {
    if specifier.starts_with("node:") {
        return Resolution::External;
    }
    if is_relative(specifier) {
        return match join_rel(parent_dir(from_file), specifier).and_then(|base| first_existing(&base, exists)) {
            Some(file) => Resolution::Internal(file),
            None => Resolution::Unresolved,
        };
    }
    // `paths` aliases: the best (longest-prefix) pattern decides; if it matches but no file
    // exists, the import is unresolved, not a package.
    let best = cfg
        .paths
        .iter()
        .filter_map(|(pattern, targets)| match_pattern(pattern, specifier).map(|(score, cap)| (score, cap, targets)))
        .max_by_key(|(score, _, _)| *score);
    if let Some((_, capture, targets)) = best {
        for target in targets {
            let abs = normalize_path(&cfg.paths_base.join(target.replacen('*', capture, 1)));
            if let Some(file) = to_project_rel(project_root, &abs).and_then(|rel| first_existing(&rel, exists)) {
                return Resolution::Internal(file);
            }
        }
        return Resolution::Unresolved;
    }
    if let Some(base) = &cfg.base_url {
        let abs = normalize_path(&base.join(specifier));
        if let Some(file) = to_project_rel(project_root, &abs).and_then(|rel| first_existing(&rel, exists)) {
            return Resolution::Internal(file);
        }
    }
    Resolution::External
}

/// Everything the call resolver needs, indexed for fast lookup.
struct Graph<'a> {
    files: &'a [IndexedFile],
    by_path: HashMap<&'a str, usize>,
    /// (file index, import index) -> what the import points at.
    resolutions: HashMap<(usize, usize), Resolution>,
    /// Symbol name -> every symbol with that name, in file order.
    by_name: HashMap<&'a str, Vec<(SymbolRef, SymbolKind, bool)>>,
}

fn callable(kind: SymbolKind) -> bool {
    matches!(kind, SymbolKind::Function | SymbolKind::Component | SymbolKind::Class)
}

impl<'a> Graph<'a> {
    fn symbol_ref(&self, file: usize, symbol: usize) -> SymbolRef {
        SymbolRef { file: self.files[file].rel_path.clone(), symbol }
    }

    fn internal_file(&self, file: usize, import: usize) -> Option<usize> {
        match self.resolutions.get(&(file, import)) {
            Some(Resolution::Internal(path)) => self.by_path.get(path.as_str()).copied(),
            _ => None,
        }
    }

    /// The symbol a file exposes under `name` (`"default"` for its default export), following
    /// `export { x } from`, `export * from` and `export { a as b }`. Cycles and deep chains end in `None`.
    fn find_export(&self, file: usize, name: &str, visited: &mut HashSet<(usize, String)>, depth: usize) -> Option<SymbolRef> {
        if depth > 8 || !visited.insert((file, name.to_string())) {
            return None;
        }
        let facts = &self.files[file].facts;
        if name == "default" {
            if let Some(i) = facts.default_export {
                return Some(self.symbol_ref(file, i));
            }
        } else {
            if let Some(i) = facts.symbols.iter().position(|s| s.exported && s.parent.is_none() && s.name == name) {
                return Some(self.symbol_ref(file, i));
            }
            if let Some((_, i)) = facts.export_aliases.iter().find(|(public, _)| public == name) {
                return Some(self.symbol_ref(file, *i));
            }
        }
        for (ii, imp) in facts.imports.iter().enumerate() {
            let Some(target) = self.internal_file(file, ii) else { continue };
            match imp.kind {
                ImportKind::ReExportNamed => {
                    for b in imp.bindings.iter().filter(|b| b.local == name) {
                        if let Some(r) = self.find_export(target, &b.imported, visited, depth + 1) {
                            return Some(r);
                        }
                    }
                }
                ImportKind::ReExportAll if name != "default" => {
                    if let Some(r) = self.find_export(target, name, visited, depth + 1) {
                        return Some(r);
                    }
                }
                _ => {}
            }
        }
        None
    }

    fn export_of(&self, file: usize, name: &str) -> Option<SymbolRef> {
        self.find_export(file, name, &mut HashSet::new(), 0)
    }

    /// The import binding a local name comes from: (import index, name in the other file).
    fn bindings(&self, file: usize) -> HashMap<&'a str, (usize, &'a str)> {
        let mut map = HashMap::new();
        for (ii, imp) in self.files[file].facts.imports.iter().enumerate() {
            if matches!(imp.kind, ImportKind::Named | ImportKind::Default | ImportKind::Namespace) {
                for b in &imp.bindings {
                    map.insert(b.local.as_str(), (ii, b.imported.as_str()));
                }
            }
        }
        map
    }

    fn name_candidates(&self, name: &str, kinds: &dyn Fn(SymbolKind) -> bool, exported_only_if_any: bool) -> Vec<SymbolRef> {
        let all: Vec<&(SymbolRef, SymbolKind, bool)> =
            self.by_name.get(name).map(|v| v.iter().filter(|(_, k, _)| kinds(*k)).collect()).unwrap_or_default();
        let any_exported = all.iter().any(|(_, _, e)| *e);
        all.into_iter()
            .filter(|(_, _, e)| !exported_only_if_any || !any_exported || *e)
            .map(|(r, _, _)| r.clone())
            .collect()
    }

    fn by_name_link(&self, candidates: Vec<SymbolRef>) -> (Option<SymbolRef>, Vec<SymbolRef>, Confidence) {
        if candidates.is_empty() || candidates.len() > MAX_CANDIDATES {
            (None, Vec::new(), Confidence::Unresolved)
        } else {
            (None, candidates, Confidence::ByName)
        }
    }

    fn link(&self, fi: usize, ci: usize, bindings: &HashMap<&str, (usize, &str)>) -> CallLink {
        let file = &self.files[fi];
        let facts = &file.facts;
        let call = &facts.calls[ci];
        let (target, candidates, confidence) = if call.local {
            (None, Vec::new(), Confidence::Unresolved)
        } else {
            match call.callee.split_once('.') {
                None => self.plain_call(fi, &call.callee, bindings),
                Some((root, rest)) => self.member_call(fi, call.caller, root, rest, bindings),
            }
        };
        CallLink { file: file.rel_path.clone(), call: ci, target, candidates, confidence }
    }

    fn through_import(&self, fi: usize, binding: (usize, &str)) -> Result<(usize, SymbolRef), Confidence> {
        match self.resolutions.get(&(fi, binding.0)) {
            Some(Resolution::External) => Err(Confidence::External),
            Some(Resolution::Internal(_)) => {
                let Some(target) = self.internal_file(fi, binding.0) else { return Err(Confidence::Unresolved) };
                match self.export_of(target, binding.1) {
                    Some(sym) => Ok((target, sym)),
                    None => Err(Confidence::Unresolved),
                }
            }
            _ => Err(Confidence::Unresolved),
        }
    }

    fn plain_call(&self, fi: usize, name: &str, bindings: &HashMap<&str, (usize, &str)>) -> (Option<SymbolRef>, Vec<SymbolRef>, Confidence) {
        let facts = &self.files[fi].facts;
        // 1. declared in this file
        let same = facts.symbols.iter().position(|s| s.name == name && (callable(s.kind) || s.kind == SymbolKind::Variable));
        if let Some(i) = same {
            return (Some(self.symbol_ref(fi, i)), Vec::new(), Confidence::SameFile);
        }
        // 2. brought in by an import
        if let Some(&binding) = bindings.get(name) {
            return match self.through_import(fi, binding) {
                Ok((_, sym)) => (Some(sym), Vec::new(), Confidence::ViaImport),
                Err(c) => (None, Vec::new(), c),
            };
        }
        // 3. a JavaScript global
        if GLOBALS.contains(&name) {
            return (None, Vec::new(), Confidence::External);
        }
        // 4. nothing explains the name: same-named symbols elsewhere, listed, never chosen
        self.by_name_link(self.name_candidates(name, &callable, true))
    }

    fn member_call(
        &self,
        fi: usize,
        caller: Option<usize>,
        root: &str,
        rest: &str,
        bindings: &HashMap<&str, (usize, &str)>,
    ) -> (Option<SymbolRef>, Vec<SymbolRef>, Confidence) {
        let facts = &self.files[fi].facts;
        let first = rest.split('.').next().unwrap_or(rest);
        let last = rest.rsplit('.').next().unwrap_or(rest);
        let method_kinds = |k: SymbolKind| matches!(k, SymbolKind::Method | SymbolKind::Function);

        if root == "this" {
            // the enclosing class, found by walking up from the calling method
            let mut cur = caller;
            let mut class = None;
            while let Some(i) = cur {
                if facts.symbols[i].kind == SymbolKind::Class {
                    class = Some(i);
                    break;
                }
                cur = facts.symbols[i].parent;
            }
            if let (Some(class), false) = (class, rest.contains('.')) {
                if let Some(m) = facts.symbols.iter().position(|s| s.kind == SymbolKind::Method && s.name == rest && s.parent == Some(class)) {
                    return (Some(self.symbol_ref(fi, m)), Vec::new(), Confidence::SameFile);
                }
            }
            return self.by_name_link(self.name_candidates(last, &|k| k == SymbolKind::Method, false));
        }
        if let Some(&binding) = bindings.get(root) {
            if binding.1 == "*" {
                // `ns.fn()`: a member of a namespace import
                return match self.resolutions.get(&(fi, binding.0)) {
                    Some(Resolution::External) => (None, Vec::new(), Confidence::External),
                    _ => match self.internal_file(fi, binding.0).and_then(|t| self.export_of(t, first)) {
                        Some(sym) => (Some(sym), Vec::new(), Confidence::ViaImport),
                        None => (None, Vec::new(), Confidence::Unresolved),
                    },
                };
            }
            return match self.through_import(fi, binding) {
                Ok((target_file, sym)) => {
                    let tf = &self.files[target_file].facts;
                    if tf.symbols[sym.symbol].kind == SymbolKind::Class {
                        // `Repo.create()`: a static method of an imported class
                        if let Some(m) = tf.symbols.iter().position(|s| s.kind == SymbolKind::Method && s.name == first && s.parent == Some(sym.symbol)) {
                            return (Some(self.symbol_ref(target_file, m)), Vec::new(), Confidence::ViaImport);
                        }
                    }
                    (Some(sym), Vec::new(), Confidence::ViaImport)
                }
                Err(c) => (None, Vec::new(), c),
            };
        }
        // `Repo.create()` where Repo is a class in this file
        if let Some(class) = facts.symbols.iter().position(|s| s.name == root && s.kind == SymbolKind::Class && s.parent.is_none()) {
            if let Some(m) = facts.symbols.iter().position(|s| s.kind == SymbolKind::Method && s.name == first && s.parent == Some(class)) {
                return (Some(self.symbol_ref(fi, m)), Vec::new(), Confidence::SameFile);
            }
        }
        if GLOBALS.contains(&root) {
            return (None, Vec::new(), Confidence::External);
        }
        // a method on an object whose type we do not know: candidates by method name
        self.by_name_link(self.name_candidates(last, &method_kinds, false))
    }
}

/// Resolves every import and call of the project. `config_for(file)` gives the `TsConfig` that
/// applies to a file; `exists(rel_path)` says whether a file is on disk.
pub fn resolve_project_with(
    project_root: &Path,
    files: &[IndexedFile],
    config_for: &dyn Fn(&str) -> TsConfig,
    exists: &dyn Fn(&str) -> bool,
) -> ResolvedProject {
    let mut by_path = HashMap::new();
    let mut by_name: HashMap<&str, Vec<(SymbolRef, SymbolKind, bool)>> = HashMap::new();
    for (fi, f) in files.iter().enumerate() {
        by_path.insert(f.rel_path.as_str(), fi);
        for (si, s) in f.facts.symbols.iter().enumerate() {
            let r = SymbolRef { file: f.rel_path.clone(), symbol: si };
            by_name.entry(s.name.as_str()).or_default().push((r, s.kind, s.exported));
        }
    }

    // imports first: calls are resolved through them
    let mut out = ResolvedProject::default();
    let mut resolutions = HashMap::new();
    let mut configs: HashMap<String, TsConfig> = HashMap::new();
    for (fi, f) in files.iter().enumerate() {
        let dir = parent_dir(&f.rel_path).to_string();
        let cfg = configs.entry(dir).or_insert_with(|| config_for(&f.rel_path));
        for (ii, imp) in f.facts.imports.iter().enumerate() {
            let resolution = resolve_specifier(cfg, project_root, &f.rel_path, &imp.specifier, exists);
            resolutions.insert((fi, ii), resolution.clone());
            out.imports.push(ImportResolution { file: f.rel_path.clone(), import: ii, resolution });
        }
    }

    let graph = Graph { files, by_path, resolutions, by_name };
    for fi in 0..files.len() {
        let bindings = graph.bindings(fi);
        for ci in 0..files[fi].facts.calls.len() {
            out.calls.push(graph.link(fi, ci, &bindings));
        }
    }
    out
}

/// Like `resolve_project_with`, reading each file's tsconfig from disk.
pub fn resolve_project(project_root: &Path, files: &[IndexedFile], exists: &dyn Fn(&str) -> bool) -> ResolvedProject {
    resolve_project_with(
        project_root,
        files,
        &|rel| load_tsconfig(project_root, &project_root.join(parent_dir(rel))),
        exists,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::code_index::language::Language;
    use crate::code_index::typescript::TypeScriptLanguage;
    use std::collections::HashSet;
    use std::path::PathBuf;

    const ROOT: &str = "/proj";

    fn cfg_alias() -> TsConfig {
        TsConfig { base_url: None, paths: vec![("@/*".into(), vec!["./*".into()])], paths_base: PathBuf::from(ROOT) }
    }

    fn files(spec: &[(&str, &str)]) -> (Vec<IndexedFile>, HashSet<String>) {
        let mut out = Vec::new();
        let mut set = HashSet::new();
        for (name, src) in spec {
            let facts = TypeScriptLanguage.parse(src, Path::new(name)).unwrap();
            out.push(IndexedFile { rel_path: name.to_string(), facts });
            set.insert(name.to_string());
        }
        (out, set)
    }

    fn resolve(spec: &[(&str, &str)]) -> (Vec<IndexedFile>, ResolvedProject) {
        let (fs, set) = files(spec);
        let r = resolve_project_with(Path::new(ROOT), &fs, &|_| cfg_alias(), &|p| set.contains(p));
        (fs, r)
    }

    fn spec(cfg: &TsConfig, from: &str, s: &str, existing: &[&str]) -> Resolution {
        let set: HashSet<String> = existing.iter().map(|s| s.to_string()).collect();
        resolve_specifier(cfg, Path::new(ROOT), from, s, &|p| set.contains(p))
    }

    fn sym(fs: &[IndexedFile], file: &str, name: &str) -> SymbolRef {
        let f = fs.iter().find(|f| f.rel_path == file).unwrap();
        SymbolRef { file: file.into(), symbol: f.facts.symbols.iter().position(|s| s.name == name).unwrap() }
    }

    /// The link of the first call to `callee` made in `file`.
    fn link<'a>(fs: &[IndexedFile], r: &'a ResolvedProject, file: &str, callee: &str) -> &'a CallLink {
        let f = fs.iter().find(|f| f.rel_path == file).unwrap();
        let call = f.facts.calls.iter().position(|c| c.callee == callee).unwrap_or_else(|| panic!("no call {callee}"));
        r.calls.iter().find(|l| l.file == file && l.call == call).unwrap()
    }

    // ---- specifiers -------------------------------------------------------------------------

    #[test]
    fn alias_at_star_resolves_to_a_file() {
        assert_eq!(spec(&cfg_alias(), "app/page.ts", "@/lib/util", &["lib/util.ts"]), Resolution::Internal("lib/util.ts".into()));
    }

    #[test]
    fn longest_path_pattern_wins() {
        let cfg = TsConfig {
            base_url: None,
            paths: vec![("@/*".into(), vec!["./*".into()]), ("@/components/*".into(), vec!["./ui/*".into()])],
            paths_base: PathBuf::from(ROOT),
        };
        assert_eq!(spec(&cfg, "a.ts", "@/components/Button", &["ui/Button.tsx", "components/Button.tsx"]), Resolution::Internal("ui/Button.tsx".into()));
    }

    #[test]
    fn base_url_resolves_bare_internal_paths() {
        let cfg = TsConfig { base_url: Some(PathBuf::from("/proj/src")), paths: vec![], paths_base: PathBuf::from("/proj/src") };
        assert_eq!(spec(&cfg, "src/a.ts", "utils/x", &["src/utils/x.ts"]), Resolution::Internal("src/utils/x.ts".into()));
        assert_eq!(spec(&cfg, "src/a.ts", "react", &[]), Resolution::External);
    }

    #[test]
    fn relative_import_tries_extensions_and_index_files() {
        let cfg = TsConfig::default();
        assert_eq!(spec(&cfg, "app/a.ts", "./b", &["app/b.ts"]), Resolution::Internal("app/b.ts".into()));
        assert_eq!(spec(&cfg, "app/a.ts", "./dir", &["app/dir/index.tsx"]), Resolution::Internal("app/dir/index.tsx".into()));
        assert_eq!(spec(&cfg, "app/a.ts", "../lib/c", &["lib/c.js"]), Resolution::Internal("lib/c.js".into()));
        assert_eq!(spec(&cfg, "app/a.ts", ".", &["app/index.ts"]), Resolution::Internal("app/index.ts".into()));
    }

    #[test]
    fn js_extension_maps_to_ts_source() {
        let cfg = TsConfig::default();
        assert_eq!(spec(&cfg, "a.ts", "./x.js", &["x.ts"]), Resolution::Internal("x.ts".into()));
        assert_eq!(spec(&cfg, "a.tsx", "./y.jsx", &["y.tsx"]), Resolution::Internal("y.tsx".into()));
    }

    #[test]
    fn non_code_files_are_internal_when_they_exist() {
        assert_eq!(spec(&TsConfig::default(), "a.ts", "./styles.css", &["styles.css"]), Resolution::Internal("styles.css".into()));
    }

    #[test]
    fn package_import_is_external() {
        let cfg = cfg_alias();
        for s in ["react", "@scope/pkg", "node:fs", "lodash/get"] {
            assert_eq!(spec(&cfg, "a.ts", s, &[]), Resolution::External, "{s}");
        }
    }

    #[test]
    fn missing_file_is_unresolved_not_external() {
        assert_eq!(spec(&cfg_alias(), "a.ts", "./nope", &[]), Resolution::Unresolved);
        assert_eq!(spec(&cfg_alias(), "a.ts", "@/nope", &[]), Resolution::Unresolved, "an alias match with no file is unresolved");
    }

    #[test]
    fn relative_import_cannot_escape_the_project() {
        assert_eq!(spec(&TsConfig::default(), "a.ts", "../../../etc/passwd", &["etc/passwd"]), Resolution::Unresolved);
    }

    // ---- calls ------------------------------------------------------------------------------

    #[test]
    fn call_in_same_file_is_same_file() {
        let (fs, r) = resolve(&[("a.ts", "function a() { b(); }\nfunction b() {}\n")]);
        let l = link(&fs, &r, "a.ts", "b");
        assert_eq!(l.confidence, Confidence::SameFile);
        assert_eq!(l.target, Some(sym(&fs, "a.ts", "b")));
    }

    #[test]
    fn call_through_named_import_is_via_import() {
        let (fs, r) = resolve(&[
            ("lib.ts", "export function helper() {}\n"),
            ("app.ts", "import { helper } from \"./lib\";\nfunction run() { helper(); }\n"),
        ]);
        let l = link(&fs, &r, "app.ts", "helper");
        assert_eq!((l.confidence, l.target.clone()), (Confidence::ViaImport, Some(sym(&fs, "lib.ts", "helper"))));
    }

    #[test]
    fn call_through_alias_import_is_via_import() {
        let (fs, r) = resolve(&[
            ("lib/util.ts", "export function fmt() {}\n"),
            ("app/page.ts", "import { fmt } from \"@/lib/util\";\nfunction p() { fmt(); }\n"),
        ]);
        assert_eq!(link(&fs, &r, "app/page.ts", "fmt").target, Some(sym(&fs, "lib/util.ts", "fmt")));
    }

    #[test]
    fn call_through_renamed_import_resolves_to_original_symbol() {
        let (fs, r) = resolve(&[
            ("lib.ts", "export function original() {}\n"),
            ("app.ts", "import { original as alias } from \"./lib\";\nfunction run() { alias(); }\n"),
        ]);
        let l = link(&fs, &r, "app.ts", "alias");
        assert_eq!((l.confidence, l.target.clone()), (Confidence::ViaImport, Some(sym(&fs, "lib.ts", "original"))));
    }

    #[test]
    fn default_import_call_resolves_to_the_default_export() {
        let (fs, r) = resolve(&[
            ("lib.ts", "export default function main() {}\n"),
            ("app.ts", "import entry from \"./lib\";\nfunction run() { entry(); }\n"),
        ]);
        assert_eq!(link(&fs, &r, "app.ts", "entry").target, Some(sym(&fs, "lib.ts", "main")));
    }

    #[test]
    fn namespace_member_call_is_via_import() {
        let (fs, r) = resolve(&[
            ("u.ts", "export function helper() {}\n"),
            ("app.ts", "import * as u from \"./u\";\nfunction run() { u.helper(); }\n"),
        ]);
        let l = link(&fs, &r, "app.ts", "u.helper");
        assert_eq!((l.confidence, l.target.clone()), (Confidence::ViaImport, Some(sym(&fs, "u.ts", "helper"))));
    }

    #[test]
    fn class_static_call_through_import_targets_the_method() {
        let (fs, r) = resolve(&[
            ("repo.ts", "export class Repo {\n  static create() {}\n}\n"),
            ("app.ts", "import { Repo } from \"./repo\";\nfunction run() { Repo.create(); }\n"),
        ]);
        let target = link(&fs, &r, "app.ts", "Repo.create").target.clone().unwrap();
        assert_eq!(target.file, "repo.ts");
        assert_eq!(fs[0].facts.symbols[target.symbol].name, "create");
    }

    #[test]
    fn constructor_and_jsx_use_resolve_to_the_class_or_component() {
        let (fs, r) = resolve(&[
            ("w.tsx", "export class Widget {}\nexport function Card() { return <div />; }\n"),
            ("app.tsx", "import { Widget, Card } from \"./w\";\nfunction run() { new Widget(); return <Card />; }\n"),
        ]);
        assert_eq!(link(&fs, &r, "app.tsx", "Widget").target, Some(sym(&fs, "w.tsx", "Widget")));
        assert_eq!(link(&fs, &r, "app.tsx", "Card").target, Some(sym(&fs, "w.tsx", "Card")));
    }

    #[test]
    fn this_method_call_is_same_file() {
        let (fs, r) = resolve(&[("a.ts", "class A {\n  find() {}\n  run() { this.find(); }\n}\n")]);
        let l = link(&fs, &r, "a.ts", "this.find");
        assert_eq!((l.confidence, l.target.clone()), (Confidence::SameFile, Some(sym(&fs, "a.ts", "find"))));
    }

    #[test]
    fn call_through_barrel_is_via_import() {
        let (fs, r) = resolve(&[
            ("lib/a.ts", "export function foo() {}\n"),
            ("lib/index.ts", "export { foo } from \"./a\";\n"),
            ("app.ts", "import { foo } from \"./lib\";\nfunction run() { foo(); }\n"),
        ]);
        let l = link(&fs, &r, "app.ts", "foo");
        assert_eq!((l.confidence, l.target.clone()), (Confidence::ViaImport, Some(sym(&fs, "lib/a.ts", "foo"))));
    }

    #[test]
    fn star_reexport_and_renamed_reexport_are_followed() {
        let (fs, r) = resolve(&[
            ("lib/a.ts", "export function foo() {}\nexport function baz() {}\n"),
            ("lib/index.ts", "export * from \"./a\";\n"),
            ("lib/named.ts", "export { baz as renamed } from \"./a\";\n"),
            ("app.ts", "import { foo } from \"./lib\";\nimport { renamed } from \"./lib/named\";\nfunction run() { foo(); renamed(); }\n"),
        ]);
        assert_eq!(link(&fs, &r, "app.ts", "foo").target, Some(sym(&fs, "lib/a.ts", "foo")));
        assert_eq!(link(&fs, &r, "app.ts", "renamed").target, Some(sym(&fs, "lib/a.ts", "baz")));
    }

    #[test]
    fn export_alias_and_default_reexport_are_followed() {
        let (fs, r) = resolve(&[
            ("a.ts", "function impl() {}\nexport { impl as api };\n"),
            ("b.ts", "export { default } from \"./c\";\n"),
            ("c.ts", "export default function dflt() {}\n"),
            ("app.ts", "import { api } from \"./a\";\nimport thing from \"./b\";\nfunction run() { api(); thing(); }\n"),
        ]);
        assert_eq!(link(&fs, &r, "app.ts", "api").target, Some(sym(&fs, "a.ts", "impl")));
        assert_eq!(link(&fs, &r, "app.ts", "thing").target, Some(sym(&fs, "c.ts", "dflt")));
    }

    #[test]
    fn reexport_cycle_terminates() {
        let (fs, r) = resolve(&[
            ("a.ts", "export * from \"./b\";\n"),
            ("b.ts", "export * from \"./a\";\n"),
            ("app.ts", "import { x } from \"./a\";\nfunction run() { x(); }\n"),
        ]);
        assert_eq!(link(&fs, &r, "app.ts", "x").confidence, Confidence::Unresolved);
    }

    #[test]
    fn import_of_a_missing_export_is_unresolved() {
        let (fs, r) = resolve(&[
            ("lib.ts", "export function other() {}\n"),
            ("app.ts", "import { gone } from \"./lib\";\nfunction run() { gone(); }\n"),
        ]);
        assert_eq!(link(&fs, &r, "app.ts", "gone").confidence, Confidence::Unresolved);
    }

    #[test]
    fn call_through_a_package_import_is_external() {
        let (fs, r) = resolve(&[("app.ts", "import { useState } from \"react\";\nfunction run() { useState(); }\n")]);
        assert_eq!(link(&fs, &r, "app.ts", "useState").confidence, Confidence::External);
    }

    #[test]
    fn two_functions_with_one_name_are_by_name_with_both_candidates() {
        let (fs, r) = resolve(&[
            ("a.ts", "export function get() {}\n"),
            ("b.ts", "export function get() {}\n"),
            ("c.ts", "function run() { get(); }\n"),
        ]);
        let l = link(&fs, &r, "c.ts", "get");
        assert_eq!(l.confidence, Confidence::ByName);
        assert_eq!(l.target, None, "a name match is never claimed as the target");
        assert_eq!(l.candidates, vec![sym(&fs, "a.ts", "get"), sym(&fs, "b.ts", "get")]);
    }

    #[test]
    fn a_single_name_match_is_still_only_by_name() {
        let (fs, r) = resolve(&[("a.ts", "export function save() {}\n"), ("c.ts", "function run() { save(); }\n")]);
        let l = link(&fs, &r, "c.ts", "save");
        assert_eq!((l.confidence, l.target.clone(), l.candidates.len()), (Confidence::ByName, None, 1));
    }

    #[test]
    fn too_many_same_named_candidates_is_unresolved_not_a_wall_of_guesses() {
        let mut spec: Vec<(String, String)> = (0..11).map(|i| (format!("f{i}.ts"), "export function get() {}\n".to_string())).collect();
        spec.push(("c.ts".into(), "function run() { get(); }\n".into()));
        let borrowed: Vec<(&str, &str)> = spec.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
        let (fs, r) = resolve(&borrowed);
        assert_eq!(link(&fs, &r, "c.ts", "get").confidence, Confidence::Unresolved);
    }

    #[test]
    fn member_call_on_an_unknown_object_with_a_unique_method_is_by_name() {
        let (fs, r) = resolve(&[
            ("svc.ts", "export class Svc {\n  persist() {}\n}\n"),
            ("app.ts", "function run(store) { store.persist(); }\n"),
        ]);
        let l = link(&fs, &r, "app.ts", "store.persist");
        assert_eq!(l.confidence, Confidence::Unresolved, "`store` is a parameter, so its type is unknown and it is local");
        let (fs2, r2) = resolve(&[
            ("svc.ts", "export class Svc {\n  persist() {}\n}\n"),
            ("app.ts", "const store = make();\nfunction run() { store.persist(); }\n"),
        ]);
        let l2 = link(&fs2, &r2, "app.ts", "store.persist");
        assert_eq!((l2.confidence, l2.target.clone(), l2.candidates.len()), (Confidence::ByName, None, 1));
    }

    #[test]
    fn unknown_callees_are_unresolved() {
        let (fs, r) = resolve(&[("a.ts", "function run() { console.log(1); mystery(); }\n")]);
        assert_eq!(link(&fs, &r, "a.ts", "console.log").confidence, Confidence::External, "a known global is not a call into the project");
        assert_eq!(link(&fs, &r, "a.ts", "mystery").confidence, Confidence::Unresolved);
    }

    #[test]
    fn a_local_variable_shadowing_an_imported_name_is_not_linked_to_the_import() {
        let (fs, r) = resolve(&[
            ("r.ts", "export function run() {}\n"),
            ("app.ts", "import { run } from \"./r\";\nfunction f() {\n  const run = make();\n  run();\n}\nfunction g(run) { run(); }\n"),
        ]);
        let f = fs.iter().find(|f| f.rel_path == "app.ts").unwrap();
        for (i, c) in f.facts.calls.iter().enumerate().filter(|(_, c)| c.callee == "run") {
            let l = r.calls.iter().find(|l| l.file == "app.ts" && l.call == i).unwrap();
            assert_eq!((l.confidence, l.target.clone()), (Confidence::Unresolved, None), "call at line {}", c.line);
        }
    }

    #[test]
    fn a_name_used_before_a_shadowing_function_is_still_linked_outside_that_function() {
        let (fs, r) = resolve(&[
            ("r.ts", "export function run() {}\n"),
            ("app.ts", "import { run } from \"./r\";\nfunction shadow(run) { run(); }\nfunction other() { run(); }\n"),
        ]);
        let f = fs.iter().find(|f| f.rel_path == "app.ts").unwrap();
        let links: Vec<_> = f.facts.calls.iter().enumerate().map(|(i, _)| r.calls.iter().find(|l| l.file == "app.ts" && l.call == i).unwrap().confidence).collect();
        assert_eq!(links, [Confidence::Unresolved, Confidence::ViaImport]);
    }

    #[test]
    fn imports_are_reported_with_their_resolution() {
        let (_fs, r) = resolve(&[
            ("lib.ts", "export function a() {}\n"),
            ("app.ts", "import { a } from \"./lib\";\nimport x from \"react\";\nimport y from \"./missing\";\n"),
        ]);
        let of = |i: usize| r.imports.iter().find(|x| x.file == "app.ts" && x.import == i).unwrap().resolution.clone();
        assert_eq!(of(0), Resolution::Internal("lib.ts".into()));
        assert_eq!(of(1), Resolution::External);
        assert_eq!(of(2), Resolution::Unresolved);
    }

    /// Measurement, not a unit test: `NJCODE_CORPUS=/path/to/repo cargo test corpus_resolution -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn corpus_resolution_rate() {
        let Ok(root) = std::env::var("NJCODE_CORPUS") else { return };
        let root = PathBuf::from(root);
        let skip = ["node_modules", ".next", "dist", ".git", "target", "build", "coverage"];
        let mut stack = vec![root.clone()];
        let mut indexed = Vec::new();
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).unwrap().flatten() {
                let path = entry.path();
                let name = entry.file_name().to_string_lossy().to_string();
                if path.is_dir() {
                    if !skip.contains(&name.as_str()) && !entry.file_type().unwrap().is_symlink() {
                        stack.push(path);
                    }
                    continue;
                }
                let Some(lang) = crate::code_index::language_for_path(&path) else { continue };
                let Ok(source) = std::fs::read_to_string(&path) else { continue };
                if source.len() > 1_000_000 {
                    continue;
                }
                if let Ok(facts) = lang.parse(&source, &path) {
                    let rel = path.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/");
                    indexed.push(IndexedFile { rel_path: rel, facts });
                }
            }
        }
        let started = std::time::Instant::now();
        let exists = |rel: &str| root.join(rel).is_file();
        let r = resolve_project(&root, &indexed, &exists);
        let elapsed = started.elapsed();

        let (mut external, mut internal, mut unresolved) = (0, 0, 0);
        let mut sample = Vec::new();
        for imp in &r.imports {
            match &imp.resolution {
                Resolution::External => external += 1,
                Resolution::Internal(_) => internal += 1,
                Resolution::Unresolved => {
                    unresolved += 1;
                    if sample.len() < 15 {
                        let f = indexed.iter().find(|f| f.rel_path == imp.file).unwrap();
                        sample.push(format!("{} -> {}", imp.file, f.facts.imports[imp.import].specifier));
                    }
                }
            }
        }
        let project_imports = internal + unresolved;
        println!("files {}, imports {}: external {external}, internal resolved {internal}, unresolved {unresolved}", indexed.len(), r.imports.len());
        println!("non-package imports resolved: {:.1}% ({internal} of {project_imports})", 100.0 * internal as f64 / project_imports.max(1) as f64);
        let mut by = std::collections::BTreeMap::new();
        for l in &r.calls {
            *by.entry(format!("{:?}", l.confidence)).or_insert(0usize) += 1;
        }
        println!("calls {}: {by:?}", r.calls.len());
        println!("resolution time {elapsed:?}");
        // Sanity checks on the two ways the numbers could flatter us.
        let mut suspicious = std::collections::BTreeMap::new();
        for imp in r.imports.iter().filter(|i| i.resolution == Resolution::External) {
            let f = indexed.iter().find(|f| f.rel_path == imp.file).unwrap();
            let spec = &f.facts.imports[imp.import].specifier;
            if spec.starts_with("@/") || spec.starts_with('~') || spec.starts_with('#') || spec.starts_with("src/") {
                *suspicious.entry(format!("{} <- {}", spec, imp.file.split('/').next().unwrap_or(""))).or_insert(0usize) += 1;
            }
        }
        println!("externals that look like project aliases: {}", suspicious.len());
        for (k, n) in suspicious.iter().take(8) {
            println!("  suspicious external: {k} x{n}");
        }
        let mut freq: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
        for l in r.calls.iter().filter(|l| l.confidence == Confidence::Unresolved) {
            let f = indexed.iter().find(|f| f.rel_path == l.file).unwrap();
            *freq.entry(f.facts.calls[l.call].callee.clone()).or_insert(0) += 1;
        }
        let mut top: Vec<_> = freq.into_iter().collect();
        top.sort_by(|a, b| b.1.cmp(&a.1));
        println!("top unresolved callees:");
        for (name, n) in top.iter().take(25) {
            println!("  {n:>5}  {name}");
        }
        for s in sample {
            println!("  unresolved: {s}");
        }
    }
}
