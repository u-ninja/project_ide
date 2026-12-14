# Team charter

People are in [ROSTER.md](ROSTER.md). `CLAUDE.md` wins over this document. Agents are prompts with a scope; they keep no memory and only the main session starts them.

## Calling the right people

| The task is about | Start with | Then |
| --- | --- | --- |
| Rust, Tauri commands, filesystem, config in `src-tauri/` | `rhea` | `sage` if it touches paths, processes or secrets |
| UI, Monaco, explorer, tokens, stores in `src/` | `finn` | `sage` for editor save/overwrite paths |
| Tests, CI, releases, updater, docs, Teeme | `quinn` | `sage` for the updater and signing |
| Reviewing a finished slice or diff | `sage` | owner fixes |
| A feature crossing Rust and UI | `rhea` first (command shape), then `finn` | `sage` |

## Delegating (token-lean)

Delegation has a cold-start cost: an agent re-reads files the main session already has. So:

- Do it in the main session when it touches 1-3 files or is a quick fix.
- Delegate only a whole self-contained plan task, a long independent investigation, or a review.
- Ask the user before starting an agent; never start one on your own.
- At most 2 agents at once, only on non-overlapping files. Never ask two the same question.
- Sage reviews at slice boundaries, not after every edit.

## Briefing

10 lines or fewer: goal, exact files, the test command, what to return (under 200 words, no file contents), what is out of scope, facts already known.

## Ways of working

Gated (Design, Build, Verify, Release; Sage signs off) for the workspace boundary, saving, signing and releases. Plain short iterations for UI work.

## Definition of done

1. Matches the plan task and its acceptance evidence.
2. `pnpm test`, `pnpm build`, `cargo test --manifest-path src-tauri/Cargo.toml` pass.
3. UI follows the mockup and is keyboard-operable.
4. User-visible changes are in `CHANGELOG.md`.
5. No secrets or user data in files, logs or commits.
6. Teeme issue commented with what was done, then moved with evidence.

## Hand-offs and escalation

Hand-offs: Done (paths), Open, Decisions, Next. Disagreements: each side states the trade-off in one paragraph; Rhea decides Rust design, Finn UI design, Sage security.

## Growing the team

At the start of each phase (and when work touches files nobody owns) run the `agent-team-setup` skill in grow mode. Expected next: `tess` (Tree-sitter, index, search) in Phase 2, `ivo` (Claude process, Ollama, router) in Phase 3, `dana` (diff engine, generation protocol, checkpoints) in Phase 4/5, git and terminal folded into `rhea` or a new agent in Phase 7. Add an agent only when its code exists.

## Safety limits

Agents never commit, push, publish or send anything off the machine unless the user asked in this session. No real credentials in the repo.
