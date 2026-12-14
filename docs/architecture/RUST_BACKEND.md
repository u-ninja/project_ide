# Rust backend

`src-tauri/src/` currently holds one module, `fs`, plus the app entry (`lib.rs`, `main.rs`).

## `fs` module

| File | Purpose |
| --- | --- |
| `boundary.rs` | `resolve_in_root(root, rel) -> Result<PathBuf, FsError>`: the workspace boundary |
| `error.rs` | `FsError`, serialized as `{"kind": "...", "detail": ...}` (camelCase) |
| `state.rs` | `ProjectState(Mutex<Option<PathBuf>>)`: the opened project root, shared as Tauri state |
| `commands.rs` | Pure functions taking a root (`project_info`, `list_dir_in`, `read_file_in`, `write_file_in`) and the four `#[tauri::command]` wrappers |

## Commands

| Command | Behaviour |
| --- | --- |
| `open_project()` | Shows the native folder dialog (Rust side, no path accepted from the UI), canonicalizes the choice, stores it as the project root, returns `{ name, root }`, or `null` if cancelled |
| `list_dir(rel)` | Folders first, then files, case-insensitive; skips `.git` and `node_modules` |
| `read_file(rel)` | Returns `{ text, mtimeMs }`; `NotText` for non-UTF-8, `TooLarge` over 5 MB |
| `write_file(rel, text, expectedMtimeMs?)` | Writes and returns the new mtime. If `expectedMtimeMs` is given and the file's mtime differs: `Stale`. Given but the file is gone: `NotFound` (not recreated). `None` means a new file or a confirmed overwrite |

## Errors

`FsError`: `NoProject`, `OutsideProject`, `NotFound`, `NotText`, `TooLarge { bytes }`,
`Stale { currentMtimeMs }`, `Io(message)`.

## Plugins and capabilities

Registered in `lib.rs`: opener (from the scaffold, unused), dialog (used from Rust for Open Folder; the UI has no
dialog permission), process (relaunch after an update), updater (desktop only). Capabilities in
`capabilities/default.json`: `core:default`, `opener:default`, `updater:default`, `process:allow-restart`,
`core:window:allow-destroy` (lets the window close after the unsaved-changes guard allows it).

## Known limits

- There is a short window between the stale-mtime check and the write in `write_file_in`.
- Only one project is open at a time.
- No process management, providers or database yet.
