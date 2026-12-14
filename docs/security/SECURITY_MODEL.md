# Security model

What is enforced today, and what is not yet.

## Enforced

- **Workspace boundary.** All filesystem access is in Rust and goes through `resolve_in_root`:
  absolute paths, `..` escapes, symlinks pointing outside the project, and dangling symlinks (which
  could redirect a write outside the project) are refused with `OutsideProject`. Covered by unit tests.
- **The UI cannot choose the project root.** `open_project` takes no path: Rust shows the native folder
  dialog and sets the root itself, so a script in the webview cannot point the backend at `/` and read the
  whole disk. The explorer drops the previous project's tabs and selection when another folder opens.
- **Index and search stay inside the project.** The code index and text search use one walker that honors `.gitignore`, skips hidden and heavy folders and never follows symlinks, so a link pointing outside the project is not read. The index database is stored in the app data folder, not the project. Search is a library call (no `rg` process, no shell). Covered by unit tests.
- **No silent overwrite.** A save sends the modified-time seen when the file was read. If the file
  changed or was deleted on disk, Rust refuses, the editor keeps the user's text, and the user
  chooses Reload or Overwrite. A deleted file is not recreated.
- **Read limits.** Files over 5 MB and non-UTF-8 files are not loaded.
- **Narrow capabilities.** Only the permissions in [RUST_BACKEND.md](../architecture/RUST_BACKEND.md) are granted;
  the process plugin is limited to restart. `opener:default` is still granted from the scaffold although nothing
  uses it (to be removed).
- **Signed updates (code in place, not yet usable).** The updater plugin verifies a signature against the
  public key in the app config before installing. The key in the config is still a placeholder, and rejection
  of a tampered bundle has not been verified end to end, so do not rely on this yet. The private signing key
  must live only with the maintainer and in GitHub secrets, never in the repo (see
  [RELEASING.md](../development/RELEASING.md)).
- **Unsaved work is protected.** Saving never overwrites silently (see above); closing a tab, opening another
  folder, closing the window and installing an update each ask first when there are unsaved edits. Quitting with
  Cmd+Q may not pass through the window-close guard: not yet verified.
- **Release notes are text.** Notes from a release are rendered as plain text, never as HTML.

## Not yet enforced or built

- **Content Security Policy:** set in `tauri.conf.json` (same-origin only; inline styles, blob workers and Tauri
  IPC allowed for the app and Monaco). The app starts with no violations; opening a file (Monaco and its workers)
  under the policy has not been verified by hand yet.
- **AI safety controls** (permission prompts, safe process execution, secret redaction, git
  checkpoints) apply to features that do not exist yet; they are required before any AI feature that
  edits files or runs commands ships.
- **Code signing:** release builds are ad-hoc signed and not notarized by Apple.
- The `.git` and `node_modules` folders are hidden from the explorer listing only; they can still be
  read if a path is requested explicitly (they are inside the project).

Report vulnerabilities as described in [SECURITY.md](../../SECURITY.md).
