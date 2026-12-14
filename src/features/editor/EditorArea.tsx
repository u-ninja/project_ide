import { useEffect, useRef, type KeyboardEvent } from "react";
import { useSelection } from "../../stores/selection";
import { ConflictBar } from "./ConflictBar";
import { DiffViewer } from "./DiffViewer";
import { SelectionToolbar } from "./SelectionToolbar";
import { useEditor, isDirty } from "./editorStore";
import { languageForPath } from "./language";
import { MonacoEditor } from "./MonacoEditor";
import { disposeModel } from "./models";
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
  const { tabs, activePath, reveal, setActive, setContent, save, closeTab, resolveConflict, openCompare, closeCompare } = useEditor();
  const active = tabs.find((t) => t.path === activePath);
  const setSelection = useSelection((s) => s.set);
  const setMode = useSelection((s) => s.setMode);
  const target = useSelection((s) => s.target);
  // Mark the pinned selection's lines, but only while its file is the one on screen.
  const highlight =
    active && target && target.path === active.path ? { startLine: target.startLine, endLine: target.endLine } : null;

  // Monaco keeps a model per file path and reuses it when the path comes back, ignoring the
  // text we pass. Dispose the model of every tab that goes away so reopening starts clean.
  const knownPaths = useRef<Set<string>>(new Set());
  useEffect(() => {
    const now = new Set(tabs.map((t) => t.path));
    for (const path of knownPaths.current) if (!now.has(path)) disposeModel(path);
    knownPaths.current = now;
  }, [tabs]);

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

  const compare = active.status === "stale" ? active.compare : undefined;

  return (
    <div className="flex h-full flex-col bg-surface" onKeyDown={onKeyDown}>
      <Tabs tabs={tabs} activePath={active.path} onSelect={setActive} onClose={requestClose} />
      <Breadcrumb path={active.path} />
      {active.status === "stale" ? (
        <ConflictBar
          message={active.error ?? "The file changed on disk"}
          onOverwrite={() => void resolveConflict(active.path, "overwrite")}
          onReload={() => void resolveConflict(active.path, "reload")}
          onCompare={() => (compare ? closeCompare(active.path) : void openCompare(active.path))}
          comparing={Boolean(compare)}
        />
      ) : active.error && active.status === "ok" ? (
        <ConflictBar message={active.error} />
      ) : null}
      <div className="relative min-h-0 flex-1">
        {active.status === "error" ? (
          <p role="alert" className="m-0 p-6 text-ui-lg text-muted">
            {active.error}
          </p>
        ) : compare ? (
          <div className="flex h-full flex-col">
            <div className="flex flex-none border-b border-line px-3.5 py-1 text-micro uppercase tracking-[0.8px] text-muted">
              <span className="flex-1">On disk now (changed by another program)</span>
              <span className="flex-1">Your edits (not saved)</span>
            </div>
            {compare.deleted && (
              <p data-testid="compare-note" className="m-0 border-b border-line px-3.5 py-1.5 text-ui text-warn">
                The file was deleted on disk, so there is nothing to compare against. Overwrite recreates it.
              </p>
            )}
            <div className="min-h-0 flex-1">
              <DiffViewer original={compare.diskText} modified={active.text} language={languageForPath(active.path)} />
            </div>
          </div>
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
            reveal={reveal && reveal.path === active.path ? { line: reveal.line, nonce: reveal.nonce } : null}
          />
        )}
        {!compare && <SelectionToolbar />}
      </div>
    </div>
  );
}
