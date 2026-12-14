# Contributing to Ninja Code

Thanks for helping. The project is at an early stage, so please open an issue
to discuss larger changes before starting work.

## Ground rules

- Use **pnpm** for all JavaScript dependencies and **Cargo** for Rust. No npm,
  yarn or bun lockfiles.
- Keep changes small and focused. Add or update tests for behavior you change.
- All filesystem and process access lives in the Rust backend.
- AI-generated changes must stay inspectable and reversible. Never overwrite
  user code silently.
- Documentation describes implemented behavior only.

## Workflow

1. Fork and create a branch.
2. `pnpm install` then `pnpm tauri dev`.
3. Run the tests (`pnpm test`, `cargo test` in `src-tauri`) before opening a PR.
4. Describe what changed and how you verified it.

By contributing you agree your work is licensed under the [MIT License](LICENSE).
