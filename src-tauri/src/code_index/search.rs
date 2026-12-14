use std::fs::File;
use std::io::Read;
use std::path::Path;

use grep_matcher::Matcher;
use grep_regex::RegexMatcherBuilder;
use grep_searcher::sinks::UTF8;
use grep_searcher::SearcherBuilder;

use serde::{Deserialize, Serialize};

use super::indexer::{project_walker, MAX_FILE_BYTES};
use super::language::IndexError;
use super::model::SymbolKind;
use super::store::Store;

#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextOptions {
    /// Treat the query as a regular expression (otherwise it is searched literally).
    #[serde(default)]
    pub regex: bool,
    #[serde(default)]
    pub case_sensitive: bool,
}

/// One matching line. `column` is 1-based in UTF-16 units (what Monaco uses). `match_start` and
/// `match_len` locate the match inside `preview` (UTF-16 units too, so the UI can highlight it).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextMatch {
    pub rel_path: String,
    pub line: u32,
    pub column: u32,
    pub preview: String,
    pub match_start: u32,
    pub match_len: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SymbolHit {
    pub name: String,
    pub kind: SymbolKind,
    pub rel_path: String,
    pub line: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResults<T> {
    pub items: Vec<T>,
    /// There were more matches than `limit`.
    pub truncated: bool,
}

/// Longest preview shown for a matching line.
const PREVIEW_CHARS: usize = 240;
/// How much context to keep before the match when a long line has to be cut.
const LEAD_CHARS: usize = 60;

fn utf16_len(s: &str) -> u32 {
    s.encode_utf16().count() as u32
}

/// Binary files contain NUL bytes near the start; they are skipped without being read in full.
fn looks_binary(path: &Path) -> bool {
    let mut buf = [0u8; 8000];
    match File::open(path).and_then(|mut f| f.read(&mut buf)) {
        Ok(n) => buf[..n].contains(&0),
        Err(_) => true, // unreadable: not worth searching
    }
}

/// Turns one matching line into a result: trimmed leading whitespace, a bounded preview centred
/// on the match, and UTF-16 offsets (JavaScript and Monaco count UTF-16 units, Rust counts bytes).
fn make_match(rel_path: &str, line_no: u64, line: &str, start: usize, end: usize) -> TextMatch {
    let column = utf16_len(&line[..start]) + 1;
    let indent = line.len() - line.trim_start().len();
    let content = &line[indent..];
    let (cs, ce) = (start.saturating_sub(indent).min(content.len()), end.saturating_sub(indent).min(content.len()));
    let chars: Vec<char> = content.chars().collect();
    let match_start_char = content[..cs].chars().count();
    let match_end_char = content[..ce].chars().count();

    let window_start = if chars.len() <= PREVIEW_CHARS { 0 } else { match_start_char.saturating_sub(LEAD_CHARS).min(chars.len() - PREVIEW_CHARS) };
    let window_end = (window_start + PREVIEW_CHARS).min(chars.len());
    let prefix = if window_start > 0 { "…" } else { "" };
    let preview: String = format!("{prefix}{}", chars[window_start..window_end].iter().collect::<String>());

    let units = |from: usize, to: usize| chars[from.min(to)..to].iter().collect::<String>().encode_utf16().count() as u32;
    let match_start = utf16_len(prefix) + units(window_start, match_start_char.max(window_start).min(window_end));
    let match_len = units(match_start_char.max(window_start), match_end_char.min(window_end));
    TextMatch { rel_path: rel_path.to_string(), line: line_no as u32, column, preview, match_start, match_len }
}

/// Longest query accepted (characters).
pub const MAX_QUERY_CHARS: usize = 1000;
/// Memory a regex may use once compiled, and for its matching cache. The library defaults (100 MB
/// and 1 GB) let one typed pattern take a lot of memory; a pattern over this is an error instead.
const REGEX_SIZE_LIMIT: usize = 10 << 20;
const REGEX_DFA_LIMIT: usize = 10 << 20;

/// Searches the text of every non-ignored file in the project (not only code files).
pub fn search_text(root: &Path, query: &str, opts: &TextOptions, limit: usize) -> Result<SearchResults<TextMatch>, IndexError> {
    search_text_while(root, query, opts, limit, &|| true)
}

/// Like `search_text`, but gives up with `Cancelled` as soon as `is_current` says a newer search
/// has replaced this one (checked before each file).
pub fn search_text_while(
    root: &Path,
    query: &str,
    opts: &TextOptions,
    limit: usize,
    is_current: &dyn Fn() -> bool,
) -> Result<SearchResults<TextMatch>, IndexError> {
    if query.is_empty() {
        return Ok(SearchResults { items: Vec::new(), truncated: false });
    }
    if query.chars().count() > MAX_QUERY_CHARS {
        return Err(IndexError::Query(format!("The search text is too long (over {MAX_QUERY_CHARS} characters).")));
    }
    // LEARN: ripgrep's engine is a library: build a matcher once, then run a searcher over each file.
    // `fixed_strings(true)` makes the query literal, so `a.c` does not match `abc`.
    let matcher = RegexMatcherBuilder::new()
        .case_insensitive(!opts.case_sensitive)
        .fixed_strings(!opts.regex)
        .size_limit(REGEX_SIZE_LIMIT)
        .dfa_size_limit(REGEX_DFA_LIMIT)
        .build(query)
        .map_err(|e| IndexError::Query(format!("Invalid regular expression: {e}")))?;
    let root = root.canonicalize()?;
    let mut searcher = SearcherBuilder::new().line_number(true).build();
    let mut walker = project_walker(&root);
    walker.sort_by_file_path(|a, b| a.cmp(b));

    let mut items: Vec<TextMatch> = Vec::new();
    let mut truncated = false;
    'files: for entry in walker.build().flatten() {
        if !is_current() {
            return Err(IndexError::Cancelled);
        }
        if !entry.file_type().is_some_and(|t| t.is_file()) {
            continue;
        }
        let path = entry.path();
        if entry.metadata().map_or(true, |m| m.len() > MAX_FILE_BYTES) || looks_binary(path) {
            continue;
        }
        let Ok(rel) = path.strip_prefix(&root) else { continue };
        let rel = rel.to_string_lossy().replace('\\', "/");
        let sink = UTF8(|line_no, line: &str| {
            let line = line.trim_end_matches(['\n', '\r']);
            if let Ok(Some(m)) = matcher.find(line.as_bytes()) {
                items.push(make_match(&rel, line_no, line, m.start(), m.end()));
            }
            // stop reading this file as soon as we are past the limit
            Ok(items.len() <= limit)
        });
        // a file that is not valid UTF-8 (or vanishes) is skipped, not an error
        let _ = searcher.search_path(&matcher, path, sink);
        if items.len() > limit {
            truncated = true;
            items.truncate(limit);
            break 'files;
        }
    }
    Ok(SearchResults { items, truncated })
}

/// Searches symbol names in the index.
pub fn search_symbols(store: &Store, query: &str, limit: usize) -> Result<SearchResults<SymbolHit>, IndexError> {
    let mut rows = store.find_symbols(query, limit + 1)?;
    let truncated = rows.len() > limit;
    rows.truncate(limit);
    let items = rows.into_iter().map(|r| SymbolHit { name: r.name, kind: r.kind, rel_path: r.rel_path, line: r.line }).collect();
    Ok(SearchResults { items, truncated })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::code_index::language::Language;
    use crate::code_index::typescript::TypeScriptLanguage;
    use std::fs;

    fn write(root: &Path, rel: &str, content: &str) {
        let p = root.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, content).unwrap();
    }
    fn text(root: &Path, q: &str) -> Vec<TextMatch> {
        search_text(root, q, &TextOptions::default(), 500).unwrap().items
    }

    #[test]
    fn finds_matches_with_line_column_and_a_trimmed_preview() {
        let t = tempfile::tempdir().unwrap();
        write(t.path(), "a.ts", "const alpha = 1;\n  return Alpha();\n");
        let m = text(t.path(), "alpha");
        assert_eq!(m.len(), 2);
        assert_eq!((m[0].rel_path.as_str(), m[0].line, m[0].column, m[0].preview.as_str(), m[0].match_start, m[0].match_len), ("a.ts", 1, 7, "const alpha = 1;", 6, 5));
        assert_eq!((m[1].line, m[1].column, m[1].preview.as_str(), m[1].match_start), (2, 10, "return Alpha();", 7));
    }

    #[test]
    fn case_insensitive_by_default_and_sensitive_when_asked() {
        let t = tempfile::tempdir().unwrap();
        write(t.path(), "a.ts", "alpha Alpha ALPHA\n");
        assert_eq!(text(t.path(), "alpha").len(), 1, "one matching line");
        let sensitive = TextOptions { case_sensitive: true, ..Default::default() };
        let r = search_text(t.path(), "Alpha", &sensitive, 500).unwrap();
        assert_eq!((r.items.len(), r.items[0].column), (1, 7));
    }

    #[test]
    fn literal_by_default_and_regex_when_asked() {
        let t = tempfile::tempdir().unwrap();
        write(t.path(), "a.ts", "a.c\nabc\n");
        assert_eq!(text(t.path(), "a.c").len(), 1, "the dot is a dot");
        let re = TextOptions { regex: true, ..Default::default() };
        assert_eq!(search_text(t.path(), "a.c", &re, 500).unwrap().items.len(), 2);
        assert_eq!(text(t.path(), "(").len(), 0, "a lone parenthesis is searched literally, not an error");
    }

    #[test]
    fn an_invalid_regex_is_a_readable_error() {
        let t = tempfile::tempdir().unwrap();
        write(t.path(), "a.ts", "x\n");
        let re = TextOptions { regex: true, ..Default::default() };
        let err = search_text(t.path(), "(", &re, 500).unwrap_err();
        assert!(matches!(err, IndexError::Query(_)));
        assert!(err.to_string().to_lowercase().contains("regular expression"), "{err}");
    }

    #[test]
    fn an_overlong_query_is_refused_with_a_message() {
        let t = tempfile::tempdir().unwrap();
        write(t.path(), "a.ts", "x\n");
        let err = search_text(t.path(), &"x".repeat(MAX_QUERY_CHARS + 1), &TextOptions::default(), 500).unwrap_err();
        assert!(matches!(err, IndexError::Query(_)), "{err}");
    }

    #[test]
    fn a_regex_too_big_to_compile_is_a_readable_error_not_a_memory_blowup() {
        let t = tempfile::tempdir().unwrap();
        write(t.path(), "a.ts", "x\n");
        let re = TextOptions { regex: true, ..Default::default() };
        let err = search_text(t.path(), r"(?:\w{100}){10}", &re, 500).unwrap_err();
        assert!(matches!(err, IndexError::Query(_)), "{err}");
    }

    #[test]
    fn a_search_that_is_no_longer_current_stops_between_files() {
        let t = tempfile::tempdir().unwrap();
        for i in 0..20 {
            write(t.path(), &format!("f{i:02}.ts"), "needle\n");
        }
        let checks = std::cell::Cell::new(0);
        let is_current = || {
            checks.set(checks.get() + 1);
            checks.get() <= 3
        };
        let r = search_text_while(t.path(), "needle", &TextOptions::default(), 500, &is_current);
        assert!(matches!(r, Err(IndexError::Cancelled)), "{r:?}");
        assert!(checks.get() <= 5, "stopped early, after {} checks", checks.get());
    }

    #[test]
    fn empty_query_finds_nothing() {
        let t = tempfile::tempdir().unwrap();
        write(t.path(), "a.ts", "x\n");
        let r = search_text(t.path(), "", &TextOptions::default(), 500).unwrap();
        assert_eq!((r.items.len(), r.truncated), (0, false));
    }

    #[test]
    fn results_are_capped_and_flagged_truncated() {
        let t = tempfile::tempdir().unwrap();
        for i in 0..30 {
            write(t.path(), &format!("f{i:02}.ts"), "needle\n");
        }
        let r = search_text(t.path(), "needle", &TextOptions::default(), 10).unwrap();
        assert_eq!((r.items.len(), r.truncated), (10, true));
        let exact = search_text(t.path(), "needle", &TextOptions::default(), 30).unwrap();
        assert_eq!((exact.items.len(), exact.truncated), (30, false), "exactly the limit is not truncated");
    }

    #[test]
    fn results_come_in_a_stable_order_by_path_components_then_line() {
        let t = tempfile::tempdir().unwrap();
        write(t.path(), "b.ts", "needle\nneedle\n");
        write(t.path(), "a/z.ts", "needle\n");
        write(t.path(), "a.ts", "needle\n");
        let order: Vec<_> = text(t.path(), "needle").into_iter().map(|m| (m.rel_path, m.line)).collect();
        // folders sort by their own name, so `a/` comes before `a.ts`
        assert_eq!(order, [("a/z.ts".to_string(), 1), ("a.ts".to_string(), 1), ("b.ts".to_string(), 1), ("b.ts".to_string(), 2)]);
    }

    #[test]
    fn binary_gitignored_hidden_and_oversized_files_are_not_searched() {
        let t = tempfile::tempdir().unwrap();
        write(t.path(), ".gitignore", "secret.txt\n");
        write(t.path(), "ok.ts", "needle\n");
        write(t.path(), "secret.txt", "needle\n");
        write(t.path(), "node_modules/p/i.js", "needle\n");
        write(t.path(), ".hidden/h.ts", "needle\n");
        fs::write(t.path().join("bin.dat"), b"needle\0\0\0 binary").unwrap();
        write(t.path(), "big.ts", &format!("needle\n{}", "// filler line\n".repeat(80_000)));
        let found: Vec<_> = text(t.path(), "needle").into_iter().map(|m| m.rel_path).collect();
        assert_eq!(found, ["ok.ts"]);
    }

    #[test]
    fn any_text_file_type_is_searched() {
        let t = tempfile::tempdir().unwrap();
        write(t.path(), "README.md", "needle\n");
        write(t.path(), "style.css", "needle\n");
        write(t.path(), "data.json", "{\"k\": \"needle\"}\n");
        assert_eq!(text(t.path(), "needle").len(), 3);
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_pointing_outside_are_not_searched() {
        let (p, outside) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        write(outside.path(), "secret.ts", "needle\n");
        write(p.path(), "in.ts", "needle\n");
        std::os::unix::fs::symlink(outside.path().join("secret.ts"), p.path().join("link.ts")).unwrap();
        std::os::unix::fs::symlink(outside.path(), p.path().join("linkdir")).unwrap();
        let found: Vec<_> = text(p.path(), "needle").into_iter().map(|m| m.rel_path).collect();
        assert_eq!(found, ["in.ts"]);
    }

    #[test]
    fn columns_and_offsets_are_utf16_units_not_bytes() {
        let t = tempfile::tempdir().unwrap();
        write(t.path(), "a.ts", "é😀 needle\n");
        let m = &text(t.path(), "needle")[0];
        // "é" is 1 unit, the emoji 2, the space 1 => the match starts at unit 4
        assert_eq!((m.column, m.match_start, m.match_len), (5, 4, 6));
    }

    #[test]
    fn very_long_lines_get_a_bounded_preview() {
        let t = tempfile::tempdir().unwrap();
        write(t.path(), "a.ts", &format!("{}needle{}\n", "x".repeat(500), "y".repeat(500)));
        let m = &text(t.path(), "needle")[0];
        assert!(m.preview.chars().count() <= 241, "{}", m.preview.chars().count());
        assert!(m.preview.contains("needle"), "the preview is centred on the match");
    }

    // ---- symbols ----------------------------------------------------------------------------

    fn store_with(sources: &[(&str, &str)]) -> (tempfile::TempDir, Store) {
        let t = tempfile::tempdir().unwrap();
        let mut s = Store::open(&t.path().join("p.sqlite")).unwrap();
        for (path, src) in sources {
            s.replace_file(path, 1, 1, &TypeScriptLanguage.parse(src, Path::new(path)).unwrap()).unwrap();
        }
        (t, s)
    }
    fn names(r: &SearchResults<SymbolHit>) -> Vec<String> {
        r.items.iter().map(|h| h.name.clone()).collect()
    }

    #[test]
    fn symbol_search_ranks_prefix_before_substring_then_shorter_names() {
        let (_t, s) = store_with(&[("a.ts", "function getUser() {}\nfunction user() {}\nfunction userService() {}\nfunction superuser() {}\n")]);
        let r = search_symbols(&s, "user", 50).unwrap();
        assert_eq!(names(&r), ["user", "userService", "getUser", "superuser"]);
    }

    #[test]
    fn symbol_search_is_case_insensitive_and_reports_location_and_kind() {
        let (_t, s) = store_with(&[("src/a.ts", "\nexport class Repository {}\n")]);
        let r = search_symbols(&s, "REPO", 50).unwrap();
        assert_eq!(r.items, [SymbolHit { name: "Repository".into(), kind: SymbolKind::Class, rel_path: "src/a.ts".into(), line: 2 }]);
    }

    #[test]
    fn symbol_search_treats_percent_and_underscore_literally() {
        let (_t, s) = store_with(&[("a.ts", "function a_b() {}\nfunction axb() {}\n")]);
        assert_eq!(names(&search_symbols(&s, "a_b", 50).unwrap()), ["a_b"]);
        assert!(search_symbols(&s, "%", 50).unwrap().items.is_empty());
    }

    #[test]
    fn symbol_search_limit_and_empty_query() {
        let (_t, s) = store_with(&[("a.ts", "function f1() {}\nfunction f2() {}\nfunction f3() {}\n")]);
        let r = search_symbols(&s, "f", 2).unwrap();
        assert_eq!((r.items.len(), r.truncated), (2, true));
        assert!(search_symbols(&s, "", 10).unwrap().items.is_empty());
    }
}
