import type { KeyboardEvent } from "react";
import { useSelection } from "../../stores/selection";
import { ConflictBar } from "./ConflictBar";
import { SelectionToolbar } from "./SelectionToolbar";
import { useEditor, isDirty } from "./editorStore";
import { languageForPath } from "./language";
import { MonacoEditor } from "./MonacoEditor";
import { Tabs } from "./Tabs";

function Breadcrumb({ path }: { path: string }) {
  const parts = path.split("/");
  return (
    <nav aria-label="Breadcrumb" className="flex h-[26px] flex-none items-center gap-1.5 px-3.5 text-micro text-muted">
      {parts.map((part, i) => (
        <span key={i} className="flex items-center gap-1.5">
          {i > 0 && <span aria-hidden="true">›</span>}
          <span className={i === parts.length - 1 ? "text-text" : undefined}>{part}</span>
        </span>
      ))}
    </nav>
  );
}

export function EditorArea() {
  const { tabs, activePath, setActive, setContent, save, closeTab, resolveConflict } = useEditor();
  const active = tabs.find((t) => t.path === activePath);
  const setSelection = useSelection((s) => s.set);
  const setMode = useSelection((s) => s.setMode);
  const target = useSelection((s) => s.target);
  // Mark the pinned selection's lines, but only while its file is the one on screen.
  const highlight =
    active && target && target.path === active.path ? { startLine: target.startLine, endLine: target.endLine } : null;

  if (!active) {
    return (
      <div className="flex h-full flex-col items-center justify-center gap-1 p-6 text-center">
        <p className="m-0 text-ui-lg text-strong">No file open</p>
        <p className="m-0 text-ui text-muted">Files you open appear here as tabs.</p>
      </div>
    );
  }

  // Cmd/Ctrl+S anywhere in the editor area. Monaco handles it itself when focused and marks
  // the event handled, so skip those to avoid saving twice.
  function onKeyDown(e: KeyboardEvent<HTMLDivElement>) {
    if (e.defaultPrevented) return;
    if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "s") {
      e.preventDefault();
      void save(active!.path);
    }
  }

  function requestClose(path: string) {
    const tab = tabs.find((t) => t.path === path);
    if (!tab) return;
    if (isDirty(tab) && !window.confirm(`Discard unsaved changes to ${path}?`)) return;
    closeTab(path, { discard: true });
  }

  return (
    <div className="flex h-full flex-col bg-surface" onKeyDown={onKeyDown}>
      <Tabs tabs={tabs} activePath={active.path} onSelect={setActive} onClose={requestClose} />
      <Breadcrumb path={active.path} />
      {active.status === "stale" ? (
        <ConflictBar
          message={active.error ?? "The file changed on disk"}
          onOverwrite={() => void resolveConflict(active.path, "overwrite")}
          onReload={() => void resolveConflict(active.path, "reload")}
        />
      ) : active.error && active.status === "ok" ? (
        <ConflictBar message={active.error} />
      ) : null}
      <div className="relative min-h-0 flex-1">
        {active.status === "error" ? (
          <p role="alert" className="m-0 p-6 text-ui-lg text-muted">
            {active.error}
          </p>
        ) : (
          <MonacoEditor
            path={active.path}
            language={languageForPath(active.path)}
            value={active.text}
            onChange={(text) => setContent(active.path, text)}
            onSave={() => void save(active.path)}
            onSelectionChange={setSelection}
            onAction={setMode}
            highlight={highlight}
          />
        )}
        <SelectionToolbar />
      </div>
    </div>
  );
}
