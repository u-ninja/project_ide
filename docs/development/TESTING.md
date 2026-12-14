# Testing

## Commands

```sh
pnpm test                                          # frontend, Vitest + Testing Library (jsdom)
cargo test --manifest-path src-tauri/Cargo.toml    # Rust unit tests
pnpm build                                         # type-check
```

## What is covered

- **Rust** (`src-tauri/src/fs/`): the workspace boundary (including symlink and dangling-symlink
  cases), the four commands (stale-write refusal, binary and oversized files, deleted files), the
  shared state, and the JSON shape of `FsError`.
- **Rust code index** (`src-tauri/src/code_index/`): parsing, resolution (aliases, barrels, tsconfig), the SQLite store and incremental indexing, search, and usages; including symlink loops, huge and binary files, deep nesting, cancel, corrupt databases. Ignored measurement tests: `NJCODE_CORPUS=/path/to/repo cargo test --manifest-path src-tauri/Cargo.toml corpus_ -- --ignored --nocapture`.
- **Frontend stores and components**: layout persistence, explorer loading and keyboard navigation,
  file-type mapping, editor tabs and the save/conflict flow, the selection store and toolbar, the
  assistant panel and Explain view, the updater state machine and dialog, release-note parsing.
- **Fakes**: `src/test/fakeDisk.ts` and `src/test/fakeBackend.ts` stand in for the Rust commands
  with the same rules (refuse binary/huge files, refuse stale writes).
- **Release script**: `scripts/release-notes.test.mjs`.

## What the tests do not prove

- Monaco's rendering, selection and decorations: Monaco needs a real browser, so the component
  tests use a stand-in. One test, `configureMonaco.test.ts`, does run against the **real**
  `monaco-editor` module, because a wrong API (the TypeScript namespace moved in 0.58) type-checks
  but crashes the app at runtime. Check Monaco behaviour by hand in `pnpm tauri dev`.
- Opening a project in the real app and watching the index fill, and comparing "Used by" with VS Code "Find All References" (checked against grep only).
- Native dialogs (Open Folder) and the actual update download-install-relaunch.
- The GitHub release workflow.

## Writing tests

Write the test first and watch it fail for the right reason. Prefer real code over mocks; mock only
the Tauri boundary (`@tauri-apps/api/core`, plugins).
