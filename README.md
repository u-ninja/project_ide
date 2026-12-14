# NJCode

An open-source, AI-native desktop IDE built around one problem: AI writes code faster than you
can understand it. NJCode is an editor where you select code and see exactly what the
assistant is working on, and where every AI change is meant to be visible, reviewable and
reversible.

> **Status: early development.** The editor foundation works. The AI features do not exist yet:
> the Explain / Edit / Ask toolbar and the assistant panel show your real selection, but nothing
> is sent to a model. See the roadmap below.

## What works today

- Desktop app (Tauri 2) with a toolbar, activity rail, and resizable explorer, editor and
  assistant panels. Panel sizes persist.
- Open any folder, browse it lazily (file-type icons, indent guides, keyboard navigation).
- Monaco editor with tabs, syntax highlighting, breadcrumb, Cmd/Ctrl+S.
- Safe saving: if a file changed on disk since you opened it, nothing is overwritten; you can compare
  the disk version with your edits side by side, then reload or overwrite. Deleted files are never silently recreated.
- Select code to get an Explain / Edit / Ask toolbar; Explain shows the selected code, file and
  lines in the assistant panel, with the lines highlighted in the editor.
- Code index (TypeScript/JavaScript): a background index of symbols, imports and calls. Explain shows
  **Used by** for the selected code with a confidence label, and the Search panel searches text and
  symbols across the project. See [code index](docs/architecture/CODE_INDEX.md).
- Signed auto-update with a "What's new" dialog (needs the maintainer's signing key before it can
  verify updates; see [releasing](docs/development/RELEASING.md)).

## Roadmap

Planned, not built: Claude Code and Ollama integration,
incremental AI authoring with reviewable diffs, architecture explorer, git, terminal, VS Code
extension compatibility (Open VSX). Tracked in the project board.

## Development

Prerequisites: Rust ([rustup](https://rustup.rs)), Node.js 22+, pnpm, and the
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your OS.

```sh
pnpm install
pnpm tauri dev                                # run the desktop app
pnpm test                                     # frontend tests (Vitest)
cargo test --manifest-path src-tauri/Cargo.toml   # Rust tests
pnpm tauri build                              # release build
```

pnpm is the only supported JavaScript package manager. Do not commit npm, yarn or bun lockfiles.

More: [setup](docs/development/DEVELOPMENT_SETUP.md), [testing](docs/development/TESTING.md),
[system architecture](docs/architecture/SYSTEM_ARCHITECTURE.md),
[code index](docs/architecture/CODE_INDEX.md),
[security model](docs/security/SECURITY_MODEL.md).

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Report vulnerabilities as described in
[SECURITY.md](SECURITY.md).

## License

[MIT](LICENSE)
