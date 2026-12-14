# NJCode

AI-native desktop IDE focused on helping developers understand AI-written code. Tauri 2 + Rust core, React 19 + TypeScript UI, Monaco editor.

## Commands

- `pnpm install`, `pnpm tauri dev`, `pnpm test`, `pnpm build`, `pnpm tauri build`
- `cargo test --manifest-path src-tauri/Cargo.toml`

## Rules

- pnpm for JavaScript, Cargo for Rust. No npm/yarn/bun lockfiles.
- All filesystem and process access lives in Rust, behind the workspace boundary (`resolve_in_root`). Never overwrite user code silently; AI changes must be reviewable and reversible.
- Docs describe implemented behaviour only.
- Design: follow the approved mockup (https://claude.ai/artifact/G8i3BpRLq9HM1LXWSAwreV).
- Plans live in `docs/superpowers/specs/` and `docs/superpowers/plans/`. Current: Phase 2 plan (code intelligence).
- Teeme project 618 (PIDE): comment what was done and move issues only with evidence.

## Team agents

`.claude/agents/` holds 4 specialist agents in 1 department (`rhea` Rust, `finn` UI, `quinn` quality and release, `sage` read-only reviewer). Who they are is in `.claude/team/ROSTER.md`; routing and rules are in `.claude/team/CHARTER.md`.

**Delegate only when it saves tokens.** Do 1-3 file changes in the main session. Hand a whole self-contained plan task or a review to the owner from the charter's routing table, and ask the user before starting any agent. Brief in 10 lines or fewer and ask for short answers. Agents never commit unless asked.

**Keep the team current.** When a task adds a new app, package, service, language or major subsystem, or touches files no agent owns, run the `agent-team-setup` skill in grow mode before finishing: add or update the owning agent, then the roster, routing table and counts.
