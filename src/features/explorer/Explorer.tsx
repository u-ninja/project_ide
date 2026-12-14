import { useMemo, useState, type KeyboardEvent } from "react";
import { Chevron, FileIcon } from "./FileIcon";
import { fileKind } from "./fileKind";
import { useExplorer, visibleRows, type Row } from "./explorerStore";

// Pixels each nesting level moves right; guides line up under the parent's chevron.
const INDENT = 14;

interface Props {
  onOpenFile?: (rel: string) => void;
}

const rowId = (rel: string) => `explorer-row-${rel}`;

export function Explorer({ onOpenFile }: Props) {
  const { project, children, expanded, error, openFolder, toggle } = useExplorer();
  const [focused, setFocused] = useState<string | null>(null);
  const rows = useMemo(() => visibleRows(children, expanded), [children, expanded]);

  if (!project) {
    return (
      <div className="flex h-full flex-col items-center justify-center gap-3 p-6 text-center">
        <div>
          <p className="m-0 text-ui-lg text-strong">No folder open</p>
          <p className="m-0 mt-1 text-ui text-muted">Open a folder to browse files.</p>
        </div>
        <button
          type="button"
          onClick={() => void openFolder()}
          className="h-7 rounded-ctl border-0 bg-accent px-3 text-ui font-semibold text-accent-ink hover:brightness-110"
        >
          Open Folder
        </button>
        {error && (
          <p role="alert" className="m-0 text-ui text-remove">
            {error}
          </p>
        )}
      </div>
    );
  }

  function activate({ entry }: Row) {
    setFocused(entry.relPath);
    if (entry.isDir) void toggle(entry.relPath);
    else onOpenFile?.(entry.relPath);
  }

  function onKeyDown(e: KeyboardEvent<HTMLDivElement>) {
    const i = rows.findIndex((r) => r.entry.relPath === focused);
    const cur = rows[i];
    const focusRow = (index: number) => {
      const row = rows[Math.max(0, Math.min(index, rows.length - 1))];
      if (row) setFocused(row.entry.relPath);
    };
    switch (e.key) {
      case "ArrowDown":
        e.preventDefault();
        focusRow(i + 1);
        break;
      case "ArrowUp":
        e.preventDefault();
        focusRow(i - 1);
        break;
      case "ArrowRight":
        e.preventDefault();
        if (cur?.entry.isDir) {
          if (expanded.has(cur.entry.relPath)) focusRow(i + 1);
          else void toggle(cur.entry.relPath);
        }
        break;
      case "ArrowLeft":
        e.preventDefault();
        if (cur?.entry.isDir && expanded.has(cur.entry.relPath)) void toggle(cur.entry.relPath);
        else if (cur) {
          // Move to the parent folder: the nearest earlier row one level up.
          for (let j = i - 1; j >= 0; j--) {
            if (rows[j].depth === cur.depth - 1) {
              focusRow(j);
              break;
            }
          }
        }
        break;
      case "Enter":
      case " ":
        e.preventDefault();
        if (cur) activate(cur);
        break;
    }
  }

  return (
    <div className="flex h-full flex-col">
      <div className="flex h-[30px] flex-none items-center justify-between px-3">
        <span className="truncate text-micro uppercase tracking-[0.8px] text-muted">{project.name}</span>
        <button
          type="button"
          onClick={() => void openFolder()}
          className="rounded-ctl border-0 bg-transparent px-1.5 py-0.5 text-micro text-muted hover:bg-hover hover:text-strong"
        >
          Open another folder
        </button>
      </div>
      {error && (
        <p role="alert" className="m-0 px-3 pb-1 text-ui text-remove">
          {error}
        </p>
      )}
      <div
        role="tree"
        aria-label="Project files"
        tabIndex={0}
        aria-activedescendant={focused ? rowId(focused) : undefined}
        onKeyDown={onKeyDown}
        className="min-h-0 flex-1 overflow-auto px-1.5 text-ui-lg outline-offset-[-2px]"
      >
        {rows.map((row) => {
          const { entry, depth } = row;
          const isFocused = entry.relPath === focused;
          const isOpen = entry.isDir && expanded.has(entry.relPath);
          return (
            <div
              key={entry.relPath}
              id={rowId(entry.relPath)}
              role="treeitem"
              aria-level={depth + 1}
              aria-selected={isFocused}
              aria-expanded={entry.isDir ? expanded.has(entry.relPath) : undefined}
              onClick={() => activate(row)}
              style={{ paddingLeft: depth * INDENT + 6 }}
              className={
                "relative flex h-6 cursor-pointer select-none items-center gap-1.5 rounded-[4px] " +
                (isFocused ? "bg-raised text-strong" : "text-text hover:bg-hover")
              }
            >
              {/* One faint vertical line per ancestor level, under that level's chevron. */}
              {Array.from({ length: depth }, (_, level) => (
                <span
                  key={level}
                  data-testid="indent-guide"
                  aria-hidden="true"
                  style={{ left: level * INDENT + 12 }}
                  className="absolute bottom-0 top-0 w-px bg-line-strong"
                />
              ))}
              {entry.isDir ? <Chevron open={isOpen} /> : <span aria-hidden="true" className="w-3 flex-none" />}
              <FileIcon kind={fileKind(entry.name, entry.isDir)} open={isOpen} />
              <span className="truncate">{entry.name}</span>
            </div>
          );
        })}
      </div>
    </div>
  );
}
