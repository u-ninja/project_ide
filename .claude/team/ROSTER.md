# Roster

4 agents, 1 department. Files are in `.claude/agents/`.

## Ninja Code

| Agent | Role | Model | Owns |
| --- | --- | --- | --- |
| `rhea` | Rust backend | sonnet | `src-tauri/**`: commands, filesystem boundary, Tauri config |
| `finn` | Frontend and UI | sonnet | `src/**`, Vite, design tokens, Monaco, stores |
| `quinn` | Quality and release | sonnet | tests gaps, `.github/**`, updater, `CHANGELOG.md`, `docs/**`, Teeme comments |
| `sage` | Reviewer (read-only) | sonnet | boundary, secrets, unsafe edits, spec fit |
