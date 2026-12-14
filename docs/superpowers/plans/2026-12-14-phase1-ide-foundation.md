# Phase 1 — IDE Foundation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A runnable Ninja Code desktop app where you open a real folder, edit files in Monaco tabs, select code to get an Explain/Edit toolbar and an Explain panel, and receive signed auto-updates with What's new.

**Architecture:** Rust owns all filesystem access behind a workspace boundary and exposes four Tauri commands. React renders the shell from CSS-variable tokens; Zustand stores hold layout, tabs and selection. Monaco is the editor; the selection toolbar and Explain panel read real selection data from it.

**Tech Stack:** Tauri 2, Rust (thiserror, serde, tempfile for tests), React 19, TypeScript 6, Vite 8, Tailwind (CSS variables), react-resizable-panels, Zustand, Monaco (workers bundled locally), Vitest + React Testing Library, tauri-plugin-dialog, tauri-plugin-updater.

**Spec:** `docs/superpowers/specs/2026-12-14-phase1-ide-foundation-design.md`. Visual reference: https://claude.ai/artifact/G8i3BpRLq9HM1LXWSAwreV

## Global Constraints

- pnpm for JavaScript, Cargo for Rust. No npm/yarn/bun lockfiles.
- Tauri 2, React 19, Vite 8, TypeScript 6 (as scaffolded). Check each new library supports them before `pnpm add`; check Tauri plugin docs at https://v2.tauri.app before using an API.
- Rust files carry short `// LEARN:` comments for a senior JS developer (JS analogies, one or two lines, only for new concepts).
- Every filesystem path goes through `resolve_in_root`; the frontend never touches the disk.
- Design tokens: surfaces `#0f1012` `#121417` `#16181b`, border `#25282c`, text `#c9ccd1`, muted `#8a8f98`, accent `#8b9bff`, diff green `#5fb878` / red `#e5646e`; Inter (UI) and JetBrains Mono (code); 24px tree rows; all focus states visible.
- Update signing private key only in the maintainer keychain and GitHub secrets, never in the repo.
- Docs describe implemented behavior only.
- Teeme (project 618): move the task to In Progress when starting, then comment what was done with short snippets, commands and test results; Done only with evidence. Issue ids: #16 tokens, #17 deps, #18 shell, #19 fs, #20 explorer, #21 Monaco, #50 updater, #22 tests/docs.

## Review Focus

1. A symlink inside the project that points outside it: read, write and list must refuse (`OutsideProject`).
2. Binary or non-UTF-8 file opened: `read_file` returns `NotText`; the UI shows a message in the tab, no crash.
3. File over 5 MB: `read_file` returns `TooLarge`; the UI explains instead of freezing Monaco.
4. Saving after the file was deleted or changed on disk: refused with `Stale` or `NotFound`; the buffer is kept and the user chooses compare or overwrite.
5. Collapsed or whitespace-only selection: no selection toolbar. Offline or failed update check: silent on launch, a plain "couldn't check" message on manual check.

---

### Task 1: Tooling and dependencies (#17)

**Files:** Modify `package.json`, `vite.config.ts`, `src-tauri/Cargo.toml`; Create `vitest.config.ts`, `src/test/setup.ts`.

**Interfaces:** Produces `pnpm test` (Vitest, jsdom) and `cargo test --manifest-path src-tauri/Cargo.toml`.

- [ ] Step 1: Confirm each library below supports Vite 8 / React 19 / TS 6 (read release notes), then `pnpm add zustand react-resizable-panels @monaco-editor/react monaco-editor @tauri-apps/plugin-dialog @tauri-apps/plugin-updater @tauri-apps/plugin-process` and `pnpm add -D tailwindcss @tailwindcss/vite vitest jsdom @testing-library/react @testing-library/jest-dom @testing-library/user-event`. Record any version blocker in Teeme instead of working around it silently.
- [ ] Step 2: Add Rust deps: `thiserror`, `tauri-plugin-dialog`, `tauri-plugin-updater`, `tauri-plugin-process`, dev-dep `tempfile`.
- [ ] Step 3: Write `src/test/setup.test.ts` asserting `1 + 1 === 2` through Vitest and run `pnpm test`; expect PASS. Run `pnpm build` and `cargo check --manifest-path src-tauri/Cargo.toml`; expect success.
- [ ] Step 4: Commit `chore: add Phase 1 dependencies and test tooling`.

### Task 2: Design tokens and app shell (#16, #18)

**Files:** Create `src/styles/tokens.css`, `src/styles/index.css`, `src/stores/layout.ts`, `src/components/layout/{AppShell,Toolbar,ActivityRail,StatusBar,BottomPanel}.tsx`; Modify `src/main.tsx`, `src/App.tsx` (render `AppShell`), `src-tauri/tauri.conf.json` (title `Ninja Code`, 1440×900, min 1100×700); Test `src/stores/layout.test.ts`, `src/components/layout/AppShell.test.tsx`.

**Interfaces:** Produces `useLayout(): { sidebarWidth:number; assistantWidth:number; bottomHeight:number; setSize(key: "sidebarWidth"|"assistantWidth"|"bottomHeight", px:number): void }`, persisted to `localStorage` key `ninja.layout`, clamped to sidebar 160–480, assistant 280–560, bottom 100–400, defaults 232, 372, 168. `AppShell` takes slots: `explorer`, `editor`, `assistant` as ReactNode props.

- [ ] Step 1: Write failing tests: `layout store clamps sizes to limits`, `layout store restores persisted sizes`, `AppShell renders banner, navigation, main, complementary and contentinfo landmarks`.
- [ ] Step 2: Run `pnpm test`; expect FAIL (modules missing).
- [ ] Step 3: Implement tokens as CSS variables matching Global Constraints plus type scale (11/12/12.5/13px) and spacing; `layout.ts` with `zustand/middleware` persist; shell regions per the mockup using `react-resizable-panels`; toolbar and status bar static per mockup (buttons are real `<button>`s, icon-only ones have `aria-label`).
- [ ] Step 4: `pnpm test` PASS. Run `pnpm tauri dev`, screenshot the window, compare with the mockup; resize a panel, restart, confirm the size persisted.
- [ ] Step 5: Commit `feat: app shell with design tokens and persistent panel sizes`.

### Task 3: Workspace boundary (#19)

**Files:** Create `src-tauri/src/fs/{mod.rs,error.rs,boundary.rs}`; Modify `src-tauri/src/lib.rs` (`mod fs;`); Test inside `boundary.rs` (`#[cfg(test)]`).

**Interfaces:** Produces `pub enum FsError { NoProject, OutsideProject, NotFound, NotText, TooLarge { bytes: u64 }, Stale { current_mtime_ms: u64 }, Io(String) }` (thiserror + `Serialize` with `#[serde(tag="kind", content="detail", rename_all="camelCase")]`) and `pub fn resolve_in_root(root: &Path, rel: &str) -> Result<PathBuf, FsError>`.

- [ ] Step 1: Write failing tests with `tempfile`: `resolves_file_inside_root`, `rejects_dotdot_escape` (`../x`), `rejects_absolute_path`, `rejects_symlink_pointing_outside` (unix), `allows_nonexistent_file_whose_parent_is_inside` (for new files), `rejects_nonexistent_file_whose_parent_is_outside`, `empty_rel_resolves_to_root`.
- [ ] Step 2: `cargo test --manifest-path src-tauri/Cargo.toml boundary`; expect FAIL.
- [ ] Step 3: Implement by canonicalizing `root`, rejecting absolute `rel`, canonicalizing the target (or its parent when the target does not exist) and requiring `starts_with(root)`. Explain `Result`, `?` and `PathBuf` vs `&Path` in `// LEARN:` comments.
- [ ] Step 4: Tests PASS. Commit `feat(fs): workspace boundary with symlink-safe path resolution`.

### Task 4: Filesystem commands (#19)

**Files:** Create `src-tauri/src/fs/commands.rs`, `src-tauri/src/fs/state.rs`; Modify `src-tauri/src/lib.rs` (register commands, `.manage(ProjectState::default())`, init dialog plugin); remove the template `greet`; Test inside `commands.rs`.

**Interfaces:** Consumes `resolve_in_root`, `FsError`. Produces `ProjectState(Mutex<Option<PathBuf>>)` and commands: `open_project(path: String) -> Result<ProjectInfo, FsError>` with `ProjectInfo { name: String, root: String }`; `list_dir(rel: String) -> Result<Vec<DirEntry>, FsError>` with `DirEntry { name: String, rel_path: String, is_dir: bool }` sorted folders first then name, skipping `.git` and `node_modules`; `read_file(rel: String) -> Result<FileContent, FsError>` with `FileContent { text: String, mtime_ms: u64 }`, refusing > 5 MB (`TooLarge`) and non-UTF-8 (`NotText`); `write_file(rel: String, text: String, expected_mtime_ms: Option<u64>) -> Result<u64, FsError>` returning the new mtime, refusing with `Stale` when the on-disk mtime differs from `expected_mtime_ms` (`None` = new file or confirmed overwrite), `NotFound` is not raised for creation. Core logic lives in plain functions taking `&Path` root so tests do not need Tauri state.

- [ ] Step 1: Write failing tests: `list_dir_sorts_folders_first_and_hides_git`, `read_file_returns_text_and_mtime`, `read_file_rejects_binary`, `read_file_rejects_over_5mb`, `write_file_updates_and_returns_new_mtime`, `write_file_refuses_when_disk_changed` (touch the file after read, expect `Stale`), `write_file_overwrites_when_expected_none`, `commands_error_without_open_project` (`NoProject`), `list_dir_rejects_outside_path`.
- [ ] Step 2: Run `cargo test ... commands`; expect FAIL.
- [ ] Step 3: Implement. `LEARN:` comments for `Mutex`, `State<'_, T>`, `#[tauri::command]`, `async` vs sync commands.
- [ ] Step 4: All Rust tests PASS; `pnpm tauri dev` still launches.
- [ ] Step 5: Commit `feat(fs): project, list, read and write commands with stale-write protection`.

### Task 5: API wrapper and explorer (#20)

**Files:** Create `src/lib/api.ts`, `src/features/explorer/{Explorer.tsx,explorerStore.ts}`, `src/types/fs.ts`; Modify `src/App.tsx`; Test `src/features/explorer/explorerStore.test.ts`, `src/features/explorer/Explorer.test.tsx`.

**Interfaces:** Produces `api.openProject(path)`, `api.listDir(rel)`, `api.readFile(rel)`, `api.writeFile(rel, text, expectedMtimeMs)` typed to the Rust structs (camelCase), and `useExplorer(): { project: ProjectInfo|null; children: Record<string, DirEntry[]>; expanded: Set<string>; openFolder(): Promise<void>; toggle(rel: string): Promise<void> }`. `openFolder` uses the dialog plugin's directory picker.

- [ ] Step 1: Failing tests (mock `@tauri-apps/api/core` `invoke`): `toggle loads children once and caches`, `openFolder resets expanded state`, `Explorer shows empty state with Open Folder button when no project`, `Explorer rows are 24px and keyboard navigable (ArrowDown/ArrowRight/Enter)`.
- [ ] Step 2: Run; expect FAIL. Step 3: implement. Step 4: PASS; manual: open a real folder in `pnpm tauri dev`, expand nested folders.
- [ ] Step 5: Commit `feat(explorer): lazy file tree with open-folder`.

### Task 6: Monaco, tabs and safe save (#21)

**Files:** Create `src/features/editor/{editorStore.ts,language.ts,EditorArea.tsx,Tabs.tsx,MonacoEditor.tsx,monacoWorkers.ts,ConflictBar.tsx}`; Test `editorStore.test.ts`, `language.test.ts`, `Tabs.test.tsx`.

**Interfaces:** Produces `languageForPath(path: string): string` (ts, tsx, js, json, md, rs, css, html, toml, yaml; fallback `plaintext`) and `useEditor()` with `tabs: Tab[]`, `activePath: string|null`, `openFile(rel)`, `closeTab(rel)`, `setContent(rel, text)`, `save(rel): Promise<void>`, `resolveConflict(rel, choice: "overwrite"|"reload")` where `Tab = { path; text; savedText; mtimeMs; status: "ok"|"stale"|"error"; error?: string }`; dirty = `text !== savedText`. Opening an already-open file focuses its tab.

- [ ] Step 1: Failing tests: `languageForPath maps extensions and falls back to plaintext`, `openFile twice focuses the existing tab`, `setContent marks tab dirty and save clears it and stores new mtime`, `save on stale error keeps the buffer and sets status stale`, `reload choice replaces text from disk`, `NotText and TooLarge errors open an error tab instead of throwing`, `closing a dirty tab asks for confirmation`.
- [ ] Step 2: Run; FAIL. Step 3: implement; configure Monaco loader for local workers (no CDN, verify in the offline run) and a Monaco theme from tokens; ⌘S saves the active tab; breadcrumb shows path segments.
- [ ] Step 4: PASS; manual: edit and save a real file; change it in another editor, save again, see the conflict bar; open a binary file and a >5 MB file.
- [ ] Step 5: Commit `feat(editor): Monaco tabs with stale-write conflict handling`.

### Task 7: Selection toolbar and Explain panel

**Files:** Create `src/stores/selection.ts`, `src/features/editor/SelectionToolbar.tsx`, `src/features/assistant/{AssistantPanel.tsx,ExplainView.tsx}`; Modify `MonacoEditor.tsx`; Test `selection.test.ts`, `SelectionToolbar.test.tsx`, `ExplainView.test.tsx`.

**Interfaces:** Produces `useSelection(): { current: { path:string; startLine:number; endLine:number; text:string } | null; mode: "explain"|"edit"|"ask"|null; set(sel|null): void; setMode(m): void }`. A selection is current only when it has non-whitespace text. `SelectionToolbar` renders Explain, Edit ⌘K, Ask ⌘L buttons positioned above the selection start; ⌘K and ⌘L set the mode too. `ExplainView` shows `file · start–end · symbol-free label`, the selected text, and a notice "AI explanations arrive in a later phase" (no fake explanation). Selected lines get a Monaco decoration with a gutter marker via `editor.createDecorationsCollection`.

- [ ] Step 1: Failing tests: `collapsed or whitespace-only selection is not current`, `toolbar hidden without a selection and visible with one`, `clicking Explain sets mode explain and opens the Assistant Explain tab`, `Cmd+K sets mode edit`, `ExplainView shows path, line range and text of the selection`, `selection clears when its tab closes`.
- [ ] Step 2: Run; FAIL. Step 3: implement. Step 4: PASS; manual compare with the mockup.
- [ ] Step 5: Commit `feat(editor): selection toolbar and Explain panel with real selection data`.

### Task 8: Release pipeline and auto-update (#50)

**Files:** Create `src/features/updater/{useUpdater.ts,UpdateDialog.tsx}`, `CHANGELOG.md`, `.github/workflows/release.yml`, `docs/development/RELEASING.md`; Modify `src-tauri/{Cargo.toml,tauri.conf.json,capabilities/default.json,src/lib.rs}`; Test `useUpdater.test.ts`, `UpdateDialog.test.tsx`.

**Interfaces:** Produces `useUpdater(): { status: "idle"|"checking"|"available"|"downloading"|"error"|"uptodate"; update: { version:string; notes:string }|null; progress:number; check(manual?:boolean): Promise<void>; install(): Promise<void> }`. On launch `check()` runs silently (errors stay `idle`); `check(true)` surfaces `error` as "Couldn't check for updates". `UpdateDialog` shows version, notes (Markdown rendered as text list), Install and restart / Later, progress.

- [ ] Step 1: Read https://v2.tauri.app/plugin/updater/ and follow its current config and permission names. Generate the signing key with the Tauri CLI; store the private key in the keychain and as GitHub secrets `TAURI_SIGNING_PRIVATE_KEY(_PASSWORD)`; put only the public key in `tauri.conf.json`. Back-up note in RELEASING.md.
- [ ] Step 2: Failing tests (mock plugin modules): `launch check with no update stays idle`, `available update exposes version and notes`, `install reports progress then relaunches`, `offline launch check is silent, manual check shows error`, `UpdateDialog Later dismisses without installing`.
- [ ] Step 3: Implement the hook, dialog, "Check for updates" entry, and the workflow (trigger on `v*` tags, `tauri-apps/tauri-action`, release body from the matching CHANGELOG section, uploads `latest.json`).
- [ ] Step 4: PASS. Evidence: build 0.1.0 and 0.1.1 locally, serve a test `latest.json`, update 0.1.0 → 0.1.1 and see the notes; edit the bundle and confirm installation is rejected. Record it in Teeme.
- [ ] Step 5: Commit `feat(updater): signed auto-update with What's new dialog and release workflow`.

### Task 9: Acceptance, release build, docs (#22, closes Phase 0 #14, #15)

**Files:** Modify `README.md`; Create `CLAUDE.md`, `docs/architecture/{SYSTEM_ARCHITECTURE,FRONTEND_ARCHITECTURE,RUST_BACKEND}.md`, `docs/security/SECURITY_MODEL.md`, `docs/development/{DEVELOPMENT_SETUP,TESTING}.md`.

- [ ] Step 1: Run `pnpm test`, `pnpm build`, `cargo test --manifest-path src-tauri/Cargo.toml`, and `pnpm tauri build`; expect all pass and a `.app`/`.dmg` bundle. Run the built app, open a folder, edit, save, select code.
- [ ] Step 2: Write the docs describing only what exists (boundary rules, commands, stores, test commands, update flow).
- [ ] Step 3: Tick acceptance criteria 1–8, 15 from the main spec with evidence in Teeme; set the Phase 1 epic to In review and ask the user to review before Done.
- [ ] Step 4: Commit `docs: Phase 1 architecture, security and testing docs`.
