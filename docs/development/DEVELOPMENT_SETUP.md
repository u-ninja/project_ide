# Development setup

## Prerequisites

- Rust (via [rustup](https://rustup.rs)); the project uses edition 2024.
- Node.js 22 or newer and **pnpm** (the only supported package manager).
- Tauri's system prerequisites for your OS: https://v2.tauri.app/start/prerequisites/
  (macOS: Xcode Command Line Tools are enough for desktop builds).
- Optional later: the Claude Code CLI and Ollama (not used yet).

## Run

```sh
pnpm install
pnpm tauri dev
```

`pnpm tauri dev` starts Vite on port 1420 and the Rust app. Webview console output and React errors
appear in that terminal, which is the fastest way to see a runtime crash.

## Useful commands

| Command | Purpose |
| --- | --- |
| `pnpm test` | Frontend tests (Vitest, jsdom) |
| `cargo test --manifest-path src-tauri/Cargo.toml` | Rust tests |
| `pnpm build` | Type-check (`tsc`) and build the frontend |
| `pnpm tauri build` | Release build: `.app` and `.dmg` under `src-tauri/target/release/bundle/` (slow: release profile with LTO) |

## Notes

- The Rust crate is `ninja-code`, its library `ninja_code_lib`.
- Monaco is bundled locally; its web workers are imported with the package's exports-map specifiers
  (`monaco-editor/language/json/json.worker?worker`), not `esm/vs/...`.
- Releasing and the updater: [RELEASING.md](RELEASING.md).
