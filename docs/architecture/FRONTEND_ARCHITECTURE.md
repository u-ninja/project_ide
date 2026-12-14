# Frontend architecture

React 19 + TypeScript 6 + Vite 8, styled with Tailwind v4 and CSS-variable design tokens.

## Layout of `src/`

| Path | Contents |
| --- | --- |
| `components/layout/` | `AppShell` (resizable regions via react-resizable-panels), `Toolbar`, `ActivityRail`, `BottomPanel`, `StatusBar` |
| `features/explorer/` | Lazy file tree (`Explorer`, `explorerStore`, `fileKind`, `FileIcon`) |
| `features/editor/` | Tabs, Monaco wrapper, save and conflict handling (`editorStore`, `EditorArea`, `Tabs`, `ConflictBar`, `MonacoEditor`, `configureMonaco`, `monacoWorkers`, `SelectionToolbar`) |
| `features/assistant/` | `AssistantPanel` (Chat / Explain / Plan / Activity tabs) and `ExplainView` |
| `features/updater/` | `useUpdater`, `UpdateDialog`, `notes` |
| `stores/` | `layout` (persisted panel sizes), `selection` |
| `lib/api.ts` | The only place that calls Rust; typed wrappers and error messages |
| `types/fs.ts` | Mirrors the Rust structs and `FsError` shapes |
| `styles/` | `tokens.css` (the `@theme` design tokens), `index.css` |

## Stores (Zustand)

- `layout`: sidebar, assistant and bottom sizes, clamped, persisted to `localStorage` (`ninja.layout`).
- `explorer`: opened project, cached folder listings, expanded folders, error.
- `editor`: tabs `{ path, text, savedText, mtimeMs, status }`. `mtimeMs` is sent with every save.
- `selection`: `current` (live selection), `target` (pinned when an action is chosen), `mode`.
  It subscribes to the editor store so selections drop when their file closes or loses focus.
- `updater`: update status, notes, download progress.

## Conventions

- Panels and tabs use real ARIA roles; icon-only buttons have `aria-label`s; decorative SVGs are `aria-hidden`.
- Components that need Monaco are kept thin; logic lives in stores so it can be tested without a browser engine.
- Design tokens: surfaces `canvas / surface / panel / raised`, one accent (periwinkle), green and red only for diffs.
  Visual reference: the approved mockup recorded in the project board.
