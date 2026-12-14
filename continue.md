# Continue here

State of NJCode at the end of Phase 2 (2026-12-14). Read this first when resuming.

## Where things are

- Branch `phase2-code-intelligence`, pushed to `origin` (head `8982a2f`). **Not merged to `main`.**
- Phase 2 epic (Teeme PIDE-3) is **In review**. Tasks #25 (index), #27 (search), #59 (Used by) are Done.
- Tests: `cargo test --manifest-path src-tauri/Cargo.toml` (151 pass, 4 ignored measurements), `pnpm test` (199), `pnpm build`, `pnpm format:check`.
- Plan, design and ledger: `docs/superpowers/plans/2026-12-14-phase2-code-intelligence.md`, `docs/superpowers/specs/2026-12-14-phase2-code-intelligence-design.md`, `.superpowers/sdd/2026-12-14-phase2-code-intelligence/progress.md` (rulings and measured numbers).
- Code index docs: `docs/architecture/CODE_INDEX.md`.

## Next steps, in order

1. **Final whole-branch review** with `sage` (read-only, opus). Give it the plan's Review Focus. Fix Critical/Important findings test-first, ledger the minors. (Ask before starting any agent, per `CLAUDE.md`.)
2. **Merge** `phase2-code-intelligence` into `main` locally if the review is clean, delete the branch, then ask before pushing `main`.
3. **Your hand checks** (the agent does not drive your windows):
   - Open a real project (e.g. Teeme), wait for the index, select a function's declaration line, press Explain, and check "Used by".
   - Compare three functions with VS Code "Find All References" (so far only compared with `grep`: 40/40, 39/39, 30/30).
   - Try the Search panel (text, regex, symbols) and click a result.
4. Update the Phase 2 epic to Done once 1-3 pass.

## Open items from Phase 1 (still true)

- Real signing key: run `pnpm tauri signer generate -w ~/.tauri/njcode.key`, put the public key in the app config and the private key in GitHub secrets. The key in the repo is a placeholder.
- Not yet verified by hand: Install-and-restart click, tampered-bundle rejection, Cmd+Q unsaved-work guard, Compare view, the GitHub release workflow.
- Leftover test processes: an installed update-test app and a Python server on 127.0.0.1:8099. Close them when you are ready.
- Deferred minors: double-click opens a file twice; `list_dir` failure after open shows the old tree; CI does not fail on the placeholder public key; actions pinned by tag, not SHA; `opener:default` is unused; non-atomic file write.

## Known limits of the code index

- TypeScript/JavaScript only. No type information, so `obj.method()` on unknown types is at best a name match.
- After any change the whole project is re-resolved (251 ms for one file on Teeme, debug build); could be made incremental.
- The watcher honors the root `.gitignore` only; a full run honors nested ones.
- Selecting inside a function body (not its declaration line) shows no "Used by".

## Later work (Teeme backlog)

- Flow explainer epic (PIDE-53): find entry points for a question or screenshot, build the flow, stepper UI, grounded explanations. Builds on the Phase 2 index.
- Phase 3 Claude Code / Ollama, Phase 4 reviewable AI edits, Phase 5 explanations, VS Code extension compatibility (PIDE-46).

## Working rules (from `CLAUDE.md` / `CLAUDE.local.md`)

- pnpm and Cargo only. All file and process access in Rust behind `resolve_in_root`. AI changes must be reviewable and reversible.
- Rust files get short `// LEARN:` comments for a senior JS developer; offer a small exercise at the end of each phase.
- Teeme project 618: move a task to In Progress when starting; comment what was done (files, commands, test results, snippets) and move to Done only with evidence.
- Merge finished, verified branches locally without asking unless there is a real concern; ask before pushing `main`.
- Frontend formatting: Prettier (`pnpm format`), tabs, no semicolons, single quotes, width 120.
