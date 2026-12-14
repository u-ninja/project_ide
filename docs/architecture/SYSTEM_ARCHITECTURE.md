# System architecture

Ninja Code is a Tauri 2 desktop app: a Rust core and a React + TypeScript UI in a system webview.

```
React UI (src/)  --invoke-->  Tauri commands (src-tauri/src/fs/commands.rs)
   stores, Monaco                     |
                                      v
                          resolve_in_root (workspace boundary)
                                      |
                                      v
                                 the filesystem
```

## Responsibilities

- **Rust owns the disk.** The UI never reads or writes files directly. It calls four commands
  (`open_project`, `list_dir`, `read_file`, `write_file`) through `src/lib/api.ts`. Every path is
  relative to the opened folder and is checked by `resolve_in_root` before use.
- **React owns presentation and interaction state.** Zustand stores hold layout, explorer, editor
  tabs, the current selection and update status.
- **Monaco** is the editor. It is bundled locally with its web workers (no network needed).

## Data flow for the core feature

1. You select code in Monaco. `MonacoEditor` reports the real file, line range, text and screen
   position to the selection store.
2. `SelectionToolbar` appears next to the selection. Choosing Explain / Edit / Ask pins the
   selection as the assistant's target.
3. `AssistantPanel` shows that pinned target; `MonacoEditor` highlights its lines.

No model is called anywhere yet. The pinned target is the input the future AI features will use.

## Not implemented yet

Everything in the roadmap beyond the editor foundation: code intelligence, model providers,
generation engine, diffs for AI changes, git, terminal, extensions.

See also: [frontend](FRONTEND_ARCHITECTURE.md), [Rust backend](RUST_BACKEND.md),
[security model](../security/SECURITY_MODEL.md).
