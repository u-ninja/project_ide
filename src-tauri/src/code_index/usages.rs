use std::collections::HashMap;

use serde::Serialize;

use super::language::IndexError;
use super::model::SymbolKind;
use super::resolve::{Confidence, Resolution, SymbolRef};
use super::store::Store;

/// One place that uses a symbol. `confidence` is `ViaImport`/`SameFile` (a certain link) or
/// `ByName` (the callee only shares a name; `candidates` lists every file that declares one).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageRef {
    pub rel_path: String,
    pub line: u32,
    /// Name of the function/method/component the use is inside; `None` at module level.
    pub caller: Option<String>,
    pub confidence: UsageConfidence,
    /// For `ByName`: project-relative paths of all same-named candidates.
    pub candidates: Vec<String>,
}

/// The confidence labels the UI shows (the `External`/`Unresolved` ones are never a usage).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum UsageConfidence {
    SameFile,
    ViaImport,
    ByName,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SymbolUsage {
    pub name: String,
    pub kind: SymbolKind,
    pub line: u32,
    pub used_by: Vec<UsageRef>,
    /// Files that import the file this symbol lives in: (project-relative path, line).
    pub imported_by: Vec<(String, u32)>,
}

/// Symbols declared on lines `start_line..=end_line` of `rel_path`, each with who uses it.
pub fn usages_for_range(store: &Store, rel_path: &str, start_line: u32, end_line: u32) -> Result<Vec<SymbolUsage>, IndexError> {
    let files = store.load_all()?;
    let Some(file) = files.iter().find(|f| f.rel_path == rel_path) else { return Ok(Vec::new()) };
    let wanted: Vec<usize> = file
        .facts
        .symbols
        .iter()
        .enumerate()
        .filter(|(_, s)| s.start_line >= start_line && s.start_line <= end_line)
        .map(|(i, _)| i)
        .collect();
    if wanted.is_empty() {
        return Ok(Vec::new());
    }
    let links = store.load_links()?;
    let by_path: HashMap<&str, &super::model::FileFacts> = files.iter().map(|f| (f.rel_path.as_str(), &f.facts)).collect();

    // Files that import this file (any import that resolved to it), once per import statement.
    let mut imported_by: Vec<(String, u32)> = links
        .imports
        .iter()
        .filter(|i| i.resolution == Resolution::Internal(rel_path.to_string()) && i.file != rel_path)
        .filter_map(|i| by_path.get(i.file.as_str()).and_then(|f| f.imports.get(i.import)).map(|imp| (i.file.clone(), imp.line)))
        .collect();
    imported_by.sort();
    imported_by.dedup();

    let mut out = Vec::new();
    for idx in wanted {
        let sym = &file.facts.symbols[idx];
        let me = SymbolRef { file: rel_path.to_string(), symbol: idx };
        let mut used_by = Vec::new();
        for link in &links.calls {
            let certain = link.target.as_ref() == Some(&me) && matches!(link.confidence, Confidence::SameFile | Confidence::ViaImport);
            let by_name = link.confidence == Confidence::ByName && link.candidates.contains(&me);
            if !certain && !by_name {
                continue;
            }
            let Some(facts) = by_path.get(link.file.as_str()) else { continue };
            let Some(call) = facts.calls.get(link.call) else { continue };
            // the declaration line itself is the definition, not a use
            if link.file == rel_path && call.line == sym.start_line && call.callee == sym.name {
                continue;
            }
            let (confidence, candidates) = if certain {
                (if link.confidence == Confidence::SameFile { UsageConfidence::SameFile } else { UsageConfidence::ViaImport }, Vec::new())
            } else {
                let mut c: Vec<String> = link.candidates.iter().map(|r| r.file.clone()).collect();
                c.sort();
                c.dedup();
                (UsageConfidence::ByName, c)
            };
            used_by.push(UsageRef {
                rel_path: link.file.clone(),
                line: call.line,
                caller: call.caller.and_then(|c| facts.symbols.get(c)).map(|s| s.name.clone()),
                confidence,
                candidates,
            });
        }
        used_by.sort_by(|a, b| (&a.rel_path, a.line).cmp(&(&b.rel_path, b.line)));
        out.push(SymbolUsage { name: sym.name.clone(), kind: sym.kind, line: sym.start_line, used_by, imported_by: imported_by.clone() });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::code_index::indexer::index_project;
    use std::fs;
    use std::sync::atomic::AtomicBool;

    fn project(files: &[(&str, &str)]) -> (tempfile::TempDir, Store) {
        let t = tempfile::tempdir().unwrap();
        for (rel, src) in files {
            let p = t.path().join(rel);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, src).unwrap();
        }
        let db = tempfile::tempdir().unwrap();
        let mut store = Store::open(&db.path().join("i.sqlite")).unwrap();
        index_project(t.path(), &mut store, &AtomicBool::new(false), &mut |_| {}).unwrap();
        std::mem::forget(db); // keep the database directory alive for the test's duration
        (t, store)
    }
    fn for_name(store: &Store, rel: &str, lines: (u32, u32)) -> Vec<SymbolUsage> {
        usages_for_range(store, rel, lines.0, lines.1).unwrap()
    }
    fn places(u: &SymbolUsage) -> Vec<(String, u32, Option<String>)> {
        let mut v: Vec<_> = u.used_by.iter().map(|r| (r.rel_path.clone(), r.line, r.caller.clone())).collect();
        v.sort();
        v
    }
    const ROOT_FILE: &str = "export function charge(n: number) {\n  return n;\n}\n";

    #[test]
    fn usages_list_callers_found_via_import() {
        let (_t, s) = project(&[
            ("lib/pay.ts", ROOT_FILE),
            ("a.ts", "import { charge } from \"./lib/pay\";\nexport function checkout() {\n  return charge(5);\n}\n"),
        ]);
        let u = &for_name(&s, "lib/pay.ts", (1, 3))[0];
        assert_eq!(u.name, "charge");
        assert_eq!(places(u), [("a.ts".to_string(), 3, Some("checkout".to_string()))]);
        assert_eq!(u.used_by[0].confidence, UsageConfidence::ViaImport);
    }

    #[test]
    fn usages_follow_an_alias_import() {
        let (_t, s) = project(&[
            ("lib/pay.ts", ROOT_FILE),
            ("a.ts", "import { charge as pay } from \"./lib/pay\";\nexport const go = () => pay(1);\n"),
        ]);
        let u = &for_name(&s, "lib/pay.ts", (1, 1))[0];
        assert_eq!(places(u), [("a.ts".to_string(), 2, Some("go".to_string()))]);
    }

    #[test]
    fn usages_follow_a_barrel_reexport() {
        let (_t, s) = project(&[
            ("lib/pay.ts", ROOT_FILE),
            ("lib/index.ts", "export { charge } from \"./pay\";\n"),
            ("a.ts", "import { charge } from \"./lib\";\nexport function run() {\n  charge(2);\n}\n"),
        ]);
        let u = &for_name(&s, "lib/pay.ts", (1, 1))[0];
        assert_eq!(places(u), [("a.ts".to_string(), 3, Some("run".to_string()))]);
    }

    #[test]
    fn usages_list_importers_of_the_file() {
        let (_t, s) = project(&[
            ("lib/pay.ts", ROOT_FILE),
            ("a.ts", "import { charge } from \"./lib/pay\";\ncharge(1);\n"),
            ("b.ts", "\nimport { charge } from \"./lib/pay\";\n"),
        ]);
        let mut importers = for_name(&s, "lib/pay.ts", (1, 1))[0].imported_by.clone();
        importers.sort();
        assert_eq!(importers, [("a.ts".to_string(), 1), ("b.ts".to_string(), 2)]);
    }

    #[test]
    fn common_name_is_by_name_with_candidates_not_a_certain_caller() {
        let (_t, s) = project(&[
            ("a/util.ts", "export function format() {}\n"),
            ("b/util.ts", "export function format() {}\n"),
            ("c.ts", "export function view(x: any) {\n  return x.format();\n}\nformat();\n"),
        ]);
        let u = &for_name(&s, "a/util.ts", (1, 1))[0];
        assert!(!u.used_by.is_empty());
        for r in &u.used_by {
            assert_eq!(r.confidence, UsageConfidence::ByName, "{r:?}");
            let mut c = r.candidates.clone();
            c.sort();
            assert_eq!(c, ["a/util.ts", "b/util.ts"]);
        }
    }

    #[test]
    fn symbol_with_no_callers_returns_an_empty_list() {
        let (_t, s) = project(&[("lib/pay.ts", ROOT_FILE)]);
        let u = &for_name(&s, "lib/pay.ts", (1, 3))[0];
        assert!(u.used_by.is_empty() && u.imported_by.is_empty());
    }

    #[test]
    fn range_with_no_symbols_returns_nothing() {
        let (_t, s) = project(&[("lib/pay.ts", ROOT_FILE)]);
        assert!(for_name(&s, "lib/pay.ts", (2, 2)).is_empty(), "line 2 declares nothing");
        assert!(for_name(&s, "missing.ts", (1, 9)).is_empty(), "unindexed file");
    }

    #[test]
    fn usages_exclude_the_definition_itself() {
        let (_t, s) = project(&[("a.ts", "export class Box {}\nexport function make() {\n  return new Box();\n}\n")]);
        let u = for_name(&s, "a.ts", (1, 1));
        assert_eq!(u.len(), 1);
        assert_eq!(places(&u[0]), [("a.ts".to_string(), 3, Some("make".to_string()))], "only the `new Box()` use, not line 1");
    }

    /// Measurement for the acceptance check: `NJCODE_CORPUS=/repo cargo test corpus_usages -- --ignored --nocapture`.
    /// Prints, for a few of the most-used exported functions, every certain usage so they can be
    /// compared with grep / VS Code "Find All References".
    #[test]
    #[ignore]
    fn corpus_usages() {
        let Ok(root) = std::env::var("NJCODE_CORPUS") else { return };
        let db = tempfile::tempdir().unwrap();
        let mut store = Store::open(&db.path().join("i.sqlite")).unwrap();
        index_project(std::path::Path::new(&root), &mut store, &AtomicBool::new(false), &mut |_| {}).unwrap();
        let files = store.load_all().unwrap();
        let mut all: Vec<(usize, String, u32, SymbolUsage)> = Vec::new();
        for f in &files {
            for s in f.facts.symbols.iter().filter(|s| s.exported && s.parent.is_none()) {
                if s.kind != crate::code_index::model::SymbolKind::Function { continue }
                if let Some(u) = usages_for_range(&store, &f.rel_path, s.start_line, s.start_line).unwrap().into_iter().find(|u| u.name == s.name) {
                    if u.used_by.len() > 40 || u.used_by.len() < 3 { continue }
                    let certain = u.used_by.iter().filter(|r| r.confidence != UsageConfidence::ByName).count();
                    all.push((certain, f.rel_path.clone(), s.start_line, u));
                }
            }
        }
        all.sort_by(|a, b| b.0.cmp(&a.0));
        let wanted = std::env::var("NJCODE_NAMES").unwrap_or_default();
        for (certain, path, line, u) in all.iter().filter(|(_, _, _, u)| wanted.is_empty() || wanted.split(',').any(|n| n == u.name)).take(if wanted.is_empty() { 3 } else { 20 }) {
            println!("== {} ({:?}) {path}:{line}: {certain} certain, {} by name, imported by {} files", u.name, u.kind, u.used_by.len() - certain, u.imported_by.len());
            for r in &u.used_by {
                println!("   {}:{} in {:?} [{:?}]", r.rel_path, r.line, r.caller, r.confidence);
            }
        }
    }
}
