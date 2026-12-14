# Ninja Code

An open-source, AI-native desktop IDE. Ninja Code writes code into the editor
incrementally, so you can see, inspect, edit, approve or reject every change,
and it helps you understand what you are building.

> **Status: early development (Phase 0).** The Tauri 2 + React + TypeScript
> scaffold exists. The IDE features below are planned, not implemented yet.

## Stack

Tauri 2 · Rust · React · TypeScript · Vite · pnpm. Planned: Monaco, Tree-sitter,
React Flow, SQLite, Claude Code CLI and Ollama.

## Development

Prerequisites: Rust (via [rustup](https://rustup.rs)), Node.js, pnpm, and the
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/) for your OS.

```sh
pnpm install
pnpm tauri dev      # run the desktop app
pnpm tauri build    # production build
```

pnpm is the only supported JavaScript package manager. Do not commit npm, yarn
or bun lockfiles.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Report vulnerabilities as described in
[SECURITY.md](SECURITY.md).

## License

[MIT](LICENSE)
