# Security model

What is enforced today, and what is not yet.

## Enforced

- **Workspace boundary.** All filesystem access is in Rust and goes through `resolve_in_root`:
  absolute paths, `..` escapes, symlinks pointing outside the project, and dangling symlinks (which
  could redirect a write outside the project) are refused with `OutsideProject`. Covered by unit tests.
- **No silent overwrite.** A save sends the modified-time seen when the file was read. If the file
  changed or was deleted on disk, Rust refuses, the editor keeps the user's text, and the user
  chooses Reload or Overwrite. A deleted file is not recreated.
- **Read limits.** Files over 5 MB and non-UTF-8 files are not loaded.
- **Least-privilege capabilities.** Only the plugin permissions listed in
  [RUST_BACKEND.md](../architecture/RUST_BACKEND.md) are granted; the process plugin is limited to restart.
- **Signed updates.** The updater verifies a signature against the public key in the app config
  before installing; unsigned or tampered bundles are rejected by the plugin. The private signing key
  lives only with the maintainer and in GitHub secrets, never in the repo. (Setup is not finished
  yet: see [RELEASING.md](../development/RELEASING.md).)
- **Release notes are text.** Notes from a release are rendered as plain text, never as HTML.

## Not yet enforced or built

- **Content Security Policy:** `app.security.csp` is `null` (no CSP). It should be set before a public release.
- **AI safety controls** (permission prompts, safe process execution, secret redaction, git
  checkpoints) apply to features that do not exist yet; they are required before any AI feature that
  edits files or runs commands ships.
- **Code signing:** release builds are ad-hoc signed and not notarized by Apple.
- The `.git` and `node_modules` folders are hidden from the explorer listing only; they can still be
  read if a path is requested explicitly (they are inside the project).

Report vulnerabilities as described in [SECURITY.md](../../SECURITY.md).
