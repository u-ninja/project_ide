# Phase 2 — Code intelligence (design)

Status: approved by the user in conversation (approach A, best-effort labelled call links).
Teeme epic PIDE-3. Builds on Phase 1 (`docs/superpowers/specs/2026-12-14-phase1-ide-foundation-design.md`).

## Intent

NJCode exists so a developer can understand AI-written code. Phase 2 builds the **project index**:
the real files, symbols, imports and calls of the opened project, plus fast text search. It is the
base for the Flow explainer (Teeme PIDE-53) and the architecture explorer. First visible payoff:
select code and see **who uses it**, from real analysis.

## Goals

- Parse TypeScript, TSX, JavaScript and JSX with Tree-sitter (extensible to more languages).
- Extract symbols (functions, arrow-function consts, classes, methods, interfaces, types, enums,
  React components, exports), raw imports and re-exports, and raw call sites.
- Resolve imports to files, including `tsconfig` `paths`/`baseUrl`/`extends`, extension and
  `index.*` resolution, and barrel re-exports. Resolve calls to symbols **with a confidence label**.
- Persist the index in SQLite and keep it current as files change.
- Text search (ripgrep's libraries, no installed `rg` needed) and symbol search, with a Search panel
  that opens a result at its line.
- A **Used by** section in the Explain panel for the pinned selection.
- Test corpus: the user's Teeme repo (~740 TS/TSX files, `@/*` alias) plus small fixtures.

## Non-goals

- Language-server accuracy (type-based resolution), refactors/rename, cross-language edges (HTTP route
  to handler, SQL), Python/Rust parsing, git history, the flow explainer itself, any AI call.

## Anti-goals

- A link shown as fact that is only a guess. Every call link carries its confidence; unresolved stays
  unresolved.
- Freezing the UI while indexing, or unbounded memory/CPU on a large repo.
- Writing anything into the user's project folder. Reading outside the opened project.

## Constraints

- Rust owns all file access; the indexer, the search and every path in results go through the Phase 1
  workspace boundary rules (files whose real path leaves the project, e.g. symlinks out, are skipped).
- pnpm and Cargo only. Check each crate against current docs and versions before use (Tree-sitter
  0.27, tree-sitter-typescript 0.23, rusqlite, ignore, grep-searcher/grep-regex, notify were current
  when this was written).
- `// LEARN:` comments on new Rust concepts. Docs describe implemented behaviour only.

## Approaches considered

- **Index storage.** (A, chosen) SQLite, incremental, stored in the app data directory keyed by the
  project root, never in the project. (B) in-memory graph rebuilt at open: simpler, slow to reopen,
  nothing to query across sessions. Chosen A because flows need queries like "callers of X".
- **Call precision.** (A, chosen) best effort through imports with labels. (B) drive TypeScript's
  language server: accurate but needs Node + TypeScript installed and is heavy. Deferred to Phase 7's
  language-server client.
- **Search.** (A, chosen) ripgrep's crates in-process. (B) spawn an installed `rg`: breaks where it is
  not installed.

## Decisions (the builder's calls, correctable)

- Index file: `<app data>/index/<hash of project root>.sqlite`; schema versioned with `PRAGMA
  user_version`; changed-file detection by mtime + size.
- Tables: `files`, `symbols` (name, kind, lines, exported, parent), `imports` (specifier, kind,
  resolved file or NULL), `calls` (caller symbol, callee name, line, resolved symbol or NULL,
  `confidence`).
- Confidence values: `same_file`, `via_import`, `by_name` (one or more candidates elsewhere; the UI
  lists them as candidates), `unresolved`.
- Skip: `node_modules`, `.git`, `dist`, `.next`, `target`, files over 1 MB, binary files. A file that
  fails to parse fully is still indexed for what parsed and flagged.
- Indexing runs on a background thread with progress events and cancellation on project switch.
- A `Language` trait per grammar (extensions, grammar, queries) so other languages plug in later.

## Slices and acceptance evidence

1. **Parse.** Language trait; TS/TSX/JS extraction of symbols, raw imports/re-exports, raw call sites.
   Evidence: fixture tests per symbol kind and for syntax errors; counts on Teeme.
2. **Resolve.** Import resolution (tsconfig paths, baseUrl, extends, extensions, index files, barrels,
   type-only, literal dynamic imports) and call resolution with confidence. Evidence: fixture projects
   including an alias and a barrel; on Teeme report the real percentage of non-package imports resolved
   and a sample of unresolved ones. No invented numbers.
3. **Store and update.** SQLite persistence, background indexing with progress and cancel, incremental
   re-index on add/change/delete/rename (notify), reconcile on reopen. Evidence: temp-project tests;
   cold and incremental timings measured on Teeme and reported.
4. **Search.** Text search (limits on results and file size, streaming) and symbol search; Search panel;
   open at line (editor reveal). Evidence: backend tests, component tests, a hand check.
5. **Used by.** Query "callers/importers of the symbols in this selection" and show them in the Explain
   panel with confidence badges; click opens at the line. Evidence: tests plus a hand check on Teeme;
   docs updated; final whole-branch review.

## Left to the builder

Module layout under `src-tauri/src/code_index/`, exact table columns and indexes, tree-sitter query
text, event names, debounce intervals, the Search panel layout (consistent with the approved design).

## Risks

- Tree-sitter name matching can be wrong for common names (`get`, `save`): mitigated by labels and
  candidate lists, never silent picks.
- Large repos: bound memory (stream files, batch inserts) and measure on Teeme before claiming speed.
- Barrel files and re-export cycles: detect cycles, cap depth.
