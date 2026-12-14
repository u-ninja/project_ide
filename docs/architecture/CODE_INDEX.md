# Code index

NJCode builds a persistent index of the open project so it can answer "who uses this?" and search
symbols without reading every file each time. Code: `src-tauri/src/code_index/`.

## What is indexed

- TypeScript, TSX, JavaScript, JSX (`.ts .tsx .js .jsx .mjs .cjs`), parsed with Tree-sitter. Other
  languages are not indexed (their files are still found by text search).
- Per file: symbols (function, class, method, interface, type alias, enum, variable, component) with
  line ranges, imports and re-exports, and call sites (including `new X()` and JSX `<X />`).
- Files over 1 MB, non-UTF-8 files, and `node_modules`, `.git`, build folders and anything in
  `.gitignore` are skipped. Symlinks are never followed.
- A file with syntax errors is still indexed with whatever could be read.

## Where it lives

One SQLite file per project in the app data folder (`<app data>/index/<hash of the project path>.sqlite`),
never inside the project. It is a cache: a damaged or newer-format file is deleted and rebuilt. If it
cannot be written, indexing is switched off with a message and the editor is unaffected.

## How it stays current

Opening a folder starts a background run (progress events `index://progress`, command `index_status`).
Unchanged files (same modified time and size) are skipped. A watcher (300 ms debounce) re-indexes
changed files and removes deleted ones. After a change the whole project is re-resolved.

## What "Used by" claims

Each use of a symbol carries a confidence:

| Label | Meaning |
| --- | --- |
| same file | declared in the same file |
| via import | reached through an import, including aliases and barrel re-exports |
| name match | nothing explains the call except a same-named symbol elsewhere; the candidate files are listed and none is claimed as the target |

Calls to packages and JavaScript globals are never shown as usages. More than 10 same-named candidates
is treated as too ambiguous and not listed.

## Limits

- Resolution is static: no type information, so `obj.method()` on a value of unknown type is a name
  match at best. Dynamic calls (`fn[x]()`, callbacks passed around) are not followed.
- `tsconfig`/`jsconfig` `paths`, `baseUrl` and relative `extends` are read; package `extends` is ignored.
- Text search (`search_text`) reads files directly using the same ignore rules; symbol search
  (`search_symbols`) uses the index and returns partial results while indexing.

## Measured (Teeme repo, 745 files, debug build)

- Imports: 2364 internal resolved, 0 unresolved. Calls: 31,000, of which 8,910 link to a project symbol with certainty (2,957 same file, 5,953 via import) and 714 are name matches.
- Cold index 2.73 s; unchanged re-run 22 ms; one changed file 251 ms (whole project re-resolved).
- Spot check of "Used by" against `grep` for three exported functions: `_delete` 40/40 call lines,
  `useOrganization` 39/39, `useUser` 30/30. Not yet compared with VS Code "Find All References".
