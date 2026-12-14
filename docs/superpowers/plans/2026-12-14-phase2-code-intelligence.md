# Phase 2 — Code Intelligence Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Index the opened project (files, symbols, imports, calls) with Tree-sitter, resolve links with honest confidence labels, persist and update the index in SQLite, add text and symbol search, and show "Used by" for the selected code in the Explain panel.

**Architecture:** A new Rust module `code_index` parses files into plain facts (symbols, raw imports, raw calls), a resolver links imports to files and calls to symbols, and a store persists everything in an SQLite file in the app data directory. Indexing runs on a background thread and emits progress events; search uses ripgrep's library crates. The UI asks Rust for search results and usages through typed commands.

**Tech Stack:** Rust (tree-sitter 0.27, tree-sitter-typescript 0.23, tree-sitter-javascript, rusqlite with `bundled`, `ignore`, grep-searcher + grep-regex + grep-matcher, notify, jsonc-parser), React 19, Zustand, Vitest.

**Spec:** `docs/superpowers/specs/2026-12-14-phase2-code-intelligence-design.md`. Builds on the Phase 1 code (`src-tauri/src/fs/`, `src/features/*`).

## Global Constraints

- pnpm and Cargo only. Check each crate's current docs and version with `cargo add`/docs before relying on an API; do not assume.
- Rust owns all file access. The indexer and search read only inside the opened project, skip any file whose real path leaves it (symlinks out), and never write into the project folder. The index lives at `<app data dir>/index/<hash of project root>.sqlite`.
- Every call link carries a confidence: `same_file`, `via_import`, `by_name` (candidates listed), `unresolved`. Never present a guess as fact.
- Skip `node_modules`, `.git`, `dist`, `.next`, `target`, files over 1 MB, binary and non-UTF-8 files. Respect `.gitignore`.
- Indexing never blocks the UI thread; it runs on a background thread with progress events and cancels on project switch.
- `// LEARN:` comments (short, JS analogies) on new Rust concepts. Docs describe implemented behaviour only.
- Teeme (project 618): move a task In Progress when starting, comment what was done with commands and measured results, Done only with evidence. Issues: #23 parser, #24 symbols, #26 dependency analysis, #25 indexer, #27 search; create "Used by in Explain panel" under epic #3 at Task 5.
- Measure on the Teeme repo (`NJCODE_CORPUS=/Users/ullasjs/Desktop/Developer/mine/teeme`) via `#[ignore]` tests run with `cargo test -- --ignored`; report the real numbers, never estimates.

## Review Focus

1. A symlink loop or a symlink pointing outside the project: skipped, no hang, nothing outside is read or reported.
2. A huge or minified file (several MB, one line) and deeply nested code: skipped or parsed without stalling or crashing (no stack overflow).
3. Switching or closing the project mid-index: the old run stops, the old project's index is untouched, results never mix projects.
4. Several functions sharing a common name (`get`, `save`): reported as `by_name` with all candidates, never as one certain target.
5. A corrupt, old-schema or locked database, or an unwritable app data dir: the index is rebuilt or indexing is disabled with a message; the editor keeps working.
6. A file deleted or changed between the scan and the parse; a non-UTF-8 source file.

---

### Task 1: Parse files into facts (#23, #24)

**Files:** Modify `src-tauri/Cargo.toml`, `src-tauri/src/lib.rs` (`pub mod code_index;`); Create `src-tauri/src/code_index/{mod.rs,model.rs,language.rs,typescript.rs}`.

**Interfaces:** Produces
```rust
pub enum SymbolKind { Function, Class, Method, Interface, TypeAlias, Enum, Variable, Component }
pub struct Symbol { pub name: String, pub kind: SymbolKind, pub start_line: u32, pub end_line: u32, pub exported: bool, pub parent: Option<usize> }
pub enum ImportKind { Named, Default, Namespace, SideEffect, ReExportNamed, ReExportAll, Dynamic }
pub struct Binding { pub imported: String, pub local: String }
pub struct RawImport { pub specifier: String, pub kind: ImportKind, pub bindings: Vec<Binding>, pub type_only: bool, pub line: u32 }
pub struct RawCall { pub callee: String, pub line: u32, pub caller: Option<usize> }  // callee "foo" or "obj.method"
pub struct FileFacts { pub symbols: Vec<Symbol>, pub imports: Vec<RawImport>, pub calls: Vec<RawCall>, pub has_syntax_errors: bool }
pub trait Language: Sync { fn id(&self) -> &'static str; fn extensions(&self) -> &'static [&'static str]; fn parse(&self, source: &str, path: &Path) -> Result<FileFacts, IndexError>; }
pub fn language_for_path(path: &Path) -> Option<&'static dyn Language>;
pub enum IndexError { Parse(String), Io(String), Store(String), /* more in later tasks */ }  // thiserror
```
`caller` and `parent` index into `FileFacts.symbols`; lines are 1-based.

- [ ] Step 1: `cargo add` tree-sitter, tree-sitter-typescript, tree-sitter-javascript (check current versions and the grammar API in each crate's docs). Add `pub mod code_index;`.
- [ ] Step 2: Write failing tests in `typescript.rs` (`#[cfg(test)]`, sources as string literals): `extracts_function_declaration`, `extracts_arrow_function_const_as_function`, `extracts_class_with_methods_and_parent_links`, `extracts_interface_type_alias_and_enum`, `marks_named_and_default_exports`, `tsx_function_returning_jsx_is_a_component`, `extracts_named_default_namespace_and_side_effect_imports`, `renamed_import_keeps_imported_and_local_names`, `extracts_reexports_named_and_star`, `type_only_imports_are_flagged`, `literal_dynamic_import_is_recorded_and_computed_one_is_not`, `calls_record_callee_line_and_enclosing_symbol`, `member_calls_keep_the_object_path`, `syntax_error_returns_partial_facts_and_flag`, `ts_and_tsx_use_their_own_grammar`, `language_for_path_matches_ts_tsx_js_jsx_mjs_cjs_and_rejects_others`.
- [ ] Step 3: Run `cargo test --manifest-path src-tauri/Cargo.toml code_index`; expect FAIL (stubs/unimplemented).
- [ ] Step 4: Implement `TypeScriptLanguage` (one struct handling ts, tsx, js, jsx via the matching grammar per extension) using Tree-sitter queries or a manual tree walk; error-tolerant (use whatever parsed; set `has_syntax_errors` when the root has error nodes). Add `LEARN:` comments for traits, `&'static dyn`, and lifetimes in the parser API.
- [ ] Step 5: Tests PASS; also run `cargo test` (whole Rust suite) and `pnpm test`. Commit `feat(index): parse TS/TSX/JS into symbols, imports and calls`.

### Task 2: Resolve imports and calls (#26)

**Files:** Create `src-tauri/src/code_index/{tsconfig.rs,resolve.rs}`; Modify `mod.rs`.

**Interfaces:** Consumes `FileFacts`. Produces
```rust
pub struct TsConfig { pub base_url: Option<PathBuf>, pub paths: Vec<(String, Vec<String>)> }
pub fn load_tsconfig(project_root: &Path, file_dir: &Path) -> TsConfig   // nearest tsconfig.json upward, JSONC, follows relative `extends`
pub enum Resolution { Internal(String /*rel path*/), External, Unresolved }
pub fn resolve_specifier(cfg: &TsConfig, project_root: &Path, from_file: &str, specifier: &str, exists: &dyn Fn(&str) -> bool) -> Resolution
pub struct SymbolRef { pub file: String, pub symbol: usize }
pub enum Confidence { SameFile, ViaImport, ByName, Unresolved }
pub struct CallLink { pub file: String, pub call: usize, pub target: Option<SymbolRef>, pub candidates: Vec<SymbolRef>, pub confidence: Confidence }
pub struct IndexedFile { pub rel_path: String, pub facts: FileFacts }
pub fn resolve_project(project_root: &Path, files: &[IndexedFile], exists: &dyn Fn(&str) -> bool) -> ResolvedProject  // import resolutions + all CallLinks
```
Resolution rules: relative specifiers; `paths` patterns with `*`; `baseUrl`; bare package names are `External`; try extensions `.ts .tsx .js .jsx` and `/index.*`; a `./x.js` import may mean `x.ts`; follow barrel re-exports (`export *`, `export { a as b } from`) up to depth 8 with cycle detection. Calls: a callee defined in the same file is `SameFile`; one reachable through an import binding (including renamed, default, namespace member `ns.fn`, and via barrels) is `ViaImport`; otherwise, if symbols with that name exist elsewhere, `ByName` with every candidate listed and no `target`; else `Unresolved`.

- [ ] Step 1: Failing tests (fixture projects built in a temp dir or as in-memory `IndexedFile`s): `tsconfig_with_comments_and_trailing_commas_parses`, `tsconfig_extends_a_relative_file`, `alias_at_star_resolves_to_a_file`, `base_url_resolves_bare_internal_paths`, `relative_import_tries_extensions_and_index_files`, `js_extension_maps_to_ts_source`, `package_import_is_external`, `missing_file_is_unresolved_not_external`, `barrel_named_reexport_is_followed`, `star_reexport_is_followed`, `reexport_cycle_terminates`, `call_in_same_file_is_same_file`, `call_through_named_import_is_via_import`, `call_through_renamed_import_resolves_to_original_symbol`, `namespace_member_call_is_via_import`, `call_through_barrel_is_via_import`, `two_functions_with_one_name_are_by_name_with_both_candidates`, `unknown_callee_is_unresolved`, `a_local_variable_shadowing_an_imported_name_is_not_linked_to_the_import` (Review Focus 4).
- [ ] Step 2: Run; expect FAIL. Step 3: Implement. Use `jsonc-parser` (check docs) or strip comments safely; do not use regexes that break strings containing `//`.
- [ ] Step 4: Add `#[ignore] corpus_resolution_rate` that reads `NJCODE_CORPUS`, parses every TS/JS file, resolves, and prints files, imports, the share of non-package imports resolved, counts per confidence, and a sample of 15 unresolved specifiers. Run it with `NJCODE_CORPUS=... cargo test corpus_resolution_rate -- --ignored --nocapture`; record the real numbers in Teeme. If resolution is poor for a reason that is a bug, fix it with a test first.
- [ ] Step 5: All tests PASS. Commit `feat(index): resolve imports (tsconfig aliases, barrels) and calls with confidence`.

### Task 3: SQLite store, background indexing, incremental updates (#25)

**Files:** Create `src-tauri/src/code_index/{store.rs,indexer.rs,watcher.rs,commands.rs,state.rs}`; Modify `lib.rs` (manage `IndexState`, register commands), `fs/commands.rs` (`open_project` starts indexing after setting the root).

**Interfaces:** Produces
```rust
pub struct Store;  // rusqlite Connection wrapper
impl Store { pub fn open(db_path: &Path) -> Result<Store, IndexError>; // creates, migrates via PRAGMA user_version; rebuilds on a newer/corrupt file
  pub fn file_meta(&self) -> Result<HashMap<String,(i64 /*mtime_ms*/, i64 /*size*/)>, IndexError>;
  pub fn replace_file(&mut self, rel: &str, mtime_ms: i64, size: i64, facts: &FileFacts) -> Result<(), IndexError>;
  pub fn remove_file(&mut self, rel: &str) -> Result<(), IndexError>;
  pub fn load_all(&self) -> Result<Vec<IndexedFile>, IndexError>;
  pub fn save_links(&mut self, resolved: &ResolvedProject) -> Result<(), IndexError>; pub fn stats(&self) -> Result<IndexStats, IndexError>; }
pub struct IndexReport { pub parsed: usize, pub skipped_unchanged: usize, pub removed: usize, pub failed: usize }
pub fn db_path_for(app_data_dir: &Path, project_root: &Path) -> PathBuf   // stable hash of the canonical root
pub fn index_project(root: &Path, store: &mut Store, cancel: &AtomicBool, progress: &mut dyn FnMut(Progress)) -> Result<IndexReport, IndexError>
// commands: index_status() -> IndexStatus { state: "idle"|"indexing"|"ready"|"disabled", done, total, files, symbols, message: Option<String> }
// events: "index://progress" with the same shape
```
Behavior: scan with `ignore::WalkBuilder` (honors `.gitignore`; no following symlinks that leave the root), compare mtime+size with `file_meta`, parse only new/changed files, remove vanished ones, then re-resolve the whole project from the loaded facts and save links. A file that disappears or changes between scan and parse is skipped for this run, not an error. The watcher (notify with a debounce) re-indexes changed paths and removes deleted ones. Starting a new run for another project sets the old run's cancel flag first. An unwritable app data dir or unusable DB sets state `disabled` with a message; nothing else breaks.

- [ ] Step 1: Failing tests (temp project + temp db): `first_run_indexes_all_supported_files`, `second_run_parses_nothing_when_unchanged` (`parsed == 0`), `changed_file_is_reparsed_and_its_symbols_replaced`, `deleted_file_is_removed_with_its_symbols_and_links`, `added_file_is_indexed`, `gitignored_and_node_modules_files_are_skipped`, `file_over_1mb_and_binary_and_non_utf8_are_skipped_without_error`, `symlink_pointing_outside_is_skipped`, `symlink_loop_terminates`, `cancel_flag_stops_the_run_and_leaves_a_consistent_store`, `file_removed_between_scan_and_parse_is_not_an_error`, `newer_schema_version_rebuilds_the_database`, `corrupt_database_file_is_rebuilt`, `db_path_differs_per_project_and_is_stable`, `links_survive_a_reopen`, `deeply_nested_source_does_not_crash` (generate ~5000 nested parens/arrays).
- [ ] Step 2: Run; FAIL. Step 3: Implement store (WAL mode, batched transactions, prepared statements), indexer, watcher (verify notify 9 API in its docs), commands, state; run indexing in `std::thread` or `spawn_blocking` and emit events with the Tauri app handle (no UI thread work).
- [ ] Step 4: Add `#[ignore] corpus_index_timing`: cold index, second run, and one touched file's incremental update, each timed; print files, symbols, db size. Run and record the real numbers in Teeme.
- [ ] Step 5: Manual: `pnpm tauri dev`, open the Teeme folder, confirm `index_status` reaches `ready` (dev log or a temporary log line) and the UI stays responsive. Commit `feat(index): persistent incremental index with background indexing`.

### Task 4: Text and symbol search, Search panel (#27)

**Files:** Create `src-tauri/src/code_index/search.rs`, `src/features/search/{searchStore.ts,SearchPanel.tsx}`, `src/stores/sidebar.ts`; Modify `commands.rs`, `src/types/index.ts` (new), `src/lib/api.ts`, `src/components/layout/ActivityRail.tsx`, `src/App.tsx`, `src/features/editor/{editorStore.ts,MonacoEditor.tsx,EditorArea.tsx}` (open at a line).

**Interfaces:** Produces
```rust
pub struct TextOptions { pub regex: bool, pub case_sensitive: bool }
pub struct TextMatch { pub rel_path: String, pub line: u32, pub column: u32, pub preview: String }
pub fn search_text(root: &Path, query: &str, opts: &TextOptions, limit: usize) -> Result<SearchResults<TextMatch>, IndexError> // SearchResults { items, truncated }
pub struct SymbolHit { pub name: String, pub kind: SymbolKind, pub rel_path: String, pub line: u32 }
pub fn search_symbols(store: &Store, query: &str, limit: usize) -> Result<SearchResults<SymbolHit>, IndexError> // prefix before substring, case-insensitive
// commands: search_text(query, opts), search_symbols(query)
```
```ts
// api: searchText(query, opts) -> { items: TextMatch[]; truncated: boolean }; searchSymbols(query) -> { items: SymbolHit[]; truncated: boolean }
// editorStore: openFileAt(rel: string, line: number): Promise<void>  (opens or focuses the tab and sets reveal: { path, line, nonce })
// sidebar store: useSidebar(): { view: "explorer" | "search"; setView(v): void }
// searchStore: { query, mode: "text" | "symbols", opts, results, truncated, searching, error, setQuery, setMode, run() }
```
Limits: 500 results per search (`truncated: true` beyond that), files over 1 MB and binary files skipped, `.gitignore` honored, paths relative, regex errors returned as a readable error.

- [ ] Step 1: Failing Rust tests: `text_search_finds_matches_with_line_column_and_preview`, `case_insensitive_by_default_and_sensitive_when_asked`, `invalid_regex_returns_a_readable_error`, `results_are_capped_and_flagged_truncated`, `binary_and_gitignored_and_large_files_are_not_searched`, `symlink_outside_is_not_searched`, `symbol_search_ranks_prefix_before_substring`, `symbol_search_is_case_insensitive`.
- [ ] Step 2: Failing TS tests: `searchStore debounces typing and runs once`, `mode switch re-runs the query`, `results group by file in the panel`, `clicking a result calls openFileAt with its line`, `Enter on a focused result opens it`, `shows truncated notice and error messages`, `rail buttons switch the sidebar between Explorer and Search`, `openFileAt opens the file and sets a reveal for that line; opening it again with another line updates the reveal`, `MonacoEditor reveal effect is skipped when the reveal belongs to another path` (component level, with the Monaco stand-in).
- [ ] Step 3: Run both suites; FAIL. Step 4: Implement (ripgrep crates `grep-regex`, `grep-searcher`, `ignore`; verify their APIs in docs). The editor reveals with `editor.revealLineInCenter` and highlights the line using the existing highlight mechanism.
- [ ] Step 5: Manual: search a string and a symbol in Teeme, open results. Commit `feat(search): text and symbol search with a Search panel`.

### Task 5: "Used by" in the Explain panel, docs, acceptance

**Files:** Create `src-tauri/src/code_index/usages.rs`, `src/features/assistant/{UsedBy.tsx,usagesStore.ts}`, `docs/architecture/CODE_INDEX.md`; Modify `commands.rs`, `ExplainView.tsx`, `src/lib/api.ts`, `src/types/index.ts`, `README.md`, `docs/security/SECURITY_MODEL.md`, `docs/development/TESTING.md`, `CLAUDE.md`.

**Interfaces:** Produces
```rust
pub struct UsageRef { pub rel_path: String, pub line: u32, pub caller: Option<String>, pub confidence: Confidence, pub candidates: Vec<String> /* rel paths, for by_name */ }
pub struct SymbolUsage { pub name: String, pub kind: SymbolKind, pub line: u32, pub used_by: Vec<UsageRef>, pub imported_by: Vec<(String /*rel path*/, u32)> }
pub fn usages_for_range(store: &Store, rel_path: &str, start_line: u32, end_line: u32) -> Result<Vec<SymbolUsage>, IndexError>  // symbols declared in the range
// command: symbol_usages(rel_path, start_line, end_line)
```
```ts
// usagesStore: { status: "idle" | "loading" | "ready" | "indexing" | "unavailable"; usages: SymbolUsage[]; load(target: Selection | null): Promise<void> }
// <UsedBy/> renders in ExplainView for the pinned target.
```

- [ ] Step 1: Failing Rust tests on a fixture project: `usages_list_callers_found_via_import`, `usages_follow_an_alias_import`, `usages_follow_a_barrel_reexport`, `usages_list_importers_of_the_file`, `common_name_is_by_name_with_candidates_not_a_certain_caller`, `symbol_with_no_callers_returns_an_empty_list`, `range_with_no_symbols_returns_nothing`, `usages_exclude_the_definition_itself`.
- [ ] Step 2: Failing TS tests: `UsedBy shows callers grouped by file with a confidence badge`, `by-name results say "matched by name only" and list candidates`, `empty state says nothing in this project calls it`, `indexing state shows progress instead of an empty list`, `index unavailable shows the reason`, `clicking a caller opens the file at its line`, `target change reloads usages and ignores a stale response` (an older request resolving after a newer one).
- [ ] Step 3: Implement. Step 4: Write `CODE_INDEX.md` (what is indexed, confidence meanings, limits, where the DB lives), update README/SECURITY_MODEL/TESTING/CLAUDE.md; run `pnpm test`, `pnpm build`, `cargo test`.
- [ ] Step 5: Acceptance on Teeme (hand check plus the ignored corpus tests): select a function in a real file, press Explain, and see its callers with correct line numbers (spot-check three against VS Code's "Find All References" and record agreements and any differences). Record the measured numbers from Tasks 2 and 3. Set the Phase 2 epic to In review; do not claim "accurate" beyond what was compared.
- [ ] Step 6: Commit `feat(index): Used by in the Explain panel, code index docs`.
