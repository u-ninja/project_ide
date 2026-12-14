# Phase 1 — IDE foundation (design)

Status: awaiting approval. Teeme epic PIDE-2. UI reference: the approved mockup
(https://claude.ai/artifact/G8i3BpRLq9HM1LXWSAwreV).

## Intent

Ninja Code exists because AI writes code faster than a developer can understand
it. Phase 1 builds the editor shell where understanding happens: open a project,
read and edit files, select code and ask "what is this?" or "change this".
Phase 1 has no AI behind those actions; it builds the surfaces and the real data
they will use (selected text, line range, file path).

## Goals

- Desktop app with four regions: toolbar, left sidebar (explorer), editor
  workspace with bottom panel, right AI panel. Panel sizes are resizable and persist.
- Open a real folder; browse it; open files in Monaco tabs; edit and save.
- Select code: a floating toolbar (Explain, Edit ⌘K, Ask ⌘L) appears; Explain
  opens the right panel with the selection highlighted and its real file, range
  and text shown. Edit and Ask open their UI with the same real selection.
- Design system from the mockup: dark neutral surfaces, one periwinkle accent,
  Inter and JetBrains Mono, compact 24px rows, visible focus states.
- Rust owns all filesystem access, with a workspace boundary.
- Auto-update: when a new version is released, the app tells the user, shows
  What's new, downloads the signed update and restarts into it.

## Non-goals

- Any AI call, Tree-sitter, search, git, terminal process, extensions.
  The bottom panel and Chat/Plan/Activity tabs are static placeholders.
- Light theme. Settings screen. Multi-window.

## Anti-goals

- A save that silently overwrites changes made on disk since the file was opened.
- A frontend that can read or write paths outside the opened folder.
- A look that drifts from the approved mockup.

## Constraints

- pnpm and Cargo only. Tauri 2, React 19, Vite 8, TypeScript 6 (versions in the
  scaffold). Verify each added library against them before installing.
- Rust code carries short `// LEARN:` comments for a JS-fluent reader.
- Docs describe implemented behaviour only.

## Approaches considered

- **A. Vertical slices (chosen):** shell, then Rust fs + explorer, then Monaco +
  tabs, then selection toolbar + Explain panel. Runnable after every slice.
- B. UI first with fake data: fastest to look at, but the data layer gets rewritten.
- C. Rust first: early backend tests, no visible progress on the part that matters.

## Stack calls (the builder's, correctable)

Tailwind with CSS-variable tokens; shadcn only for accessible primitives (menus,
dialogs); react-resizable-panels; Zustand; Monaco with locally bundled workers
(no CDN); Tauri dialog plugin for Open Folder; thiserror for typed Rust errors.

## Slices and acceptance evidence

1. **Shell and tokens.** Window titled Ninja Code, sensible default size. Regions
   render and resize; sizes persist across restart. Evidence: screenshot vs mockup,
   Vitest for the persistence store.
2. **Rust fs and explorer.** Commands: `open_project`, `list_dir`, `read_file`,
   `write_file`, all rejecting paths outside the project root (including `..` and
   symlink escapes). Explorer loads folders lazily. Evidence: Rust unit tests for
   the boundary, a manual open of a real folder.
3. **Monaco, tabs, save.** Language detection, multiple tabs, dirty dot, ⌘S.
   `write_file` takes the file's modified time from when it was read and refuses
   if disk changed since; the UI offers compare or overwrite. Evidence: tests for
   the stale-write refusal, manual edit-save round trip.
4. **Selection toolbar and Explain panel.** Toolbar placed from Monaco selection
   events; Explain shows file, range, selected text; selected lines stay highlighted
   with a gutter marker. Evidence: component tests, manual check.

5. **Release pipeline and auto-update.** Tauri updater plugin (verify its current
   docs first). Pushing a version tag runs a GitHub Actions build that publishes a
   GitHub Release with signed installers and a `latest.json` manifest whose `notes`
   come from the release notes (written from CHANGELOG.md). The app checks on launch
   and on demand, shows a What's new dialog (version, notes, Install and restart /
   Later), downloads with progress, verifies the signature, installs, relaunches.
   Evidence: build two versions locally, serve a test manifest, update 0.1.0 to
   0.1.1 and see the notes; a tampered or unsigned bundle is rejected.
   Constraints: the update signing private key lives only in GitHub secrets and the
   maintainer's keychain, never in the repo; the public key is in `tauri.conf.json`.
   macOS: the updater signature is separate from Apple code signing. Without an
   Apple Developer ID and notarization, first installs show a Gatekeeper warning;
   that is a distribution decision for the maintainer, noted but not solved here.

## Left to the builder

File layout under `src/features/*` and `src-tauri/src/*`, exact token values
(taken from the mockup), keyboard shortcut wiring, test file organisation.
