import { useEffect } from "react";
import { useSelection } from "../../stores/selection";

const btn = "h-6 rounded-[5px] border-0 bg-transparent px-2.5 text-ui text-strong hover:bg-hover";

// Floating Explain / Edit / Ask buttons next to the selected code. Also owns the keyboard
// shortcuts (Cmd/Ctrl+K edit, Cmd/Ctrl+L ask), because Monaco swallows them when focused.
export function SelectionToolbar() {
  const current = useSelection((s) => s.current);
  const setMode = useSelection((s) => s.setMode);

  useEffect(() => {
    function onKeyDown(e: KeyboardEvent) {
      if (!(e.metaKey || e.ctrlKey) || e.shiftKey || e.altKey) return;
      const key = e.key.toLowerCase();
      if (key === "k") {
        e.preventDefault();
        setMode("edit");
      } else if (key === "l") {
        e.preventDefault();
        setMode("ask");
      }
    }
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [setMode]);

  if (!current) return null;
  const { anchor } = current;
  // Above the selection when there is room, otherwise just below its first line.
  const above = anchor.top - 40;
  const top = above >= 4 ? above : anchor.top + anchor.height + 6;

  return (
    <div
      role="toolbar"
      aria-label="Selection actions"
      style={{ top, left: Math.max(8, anchor.left) }}
      // Keep focus and the selection in the editor when a button is pressed.
      onMouseDown={(e) => e.preventDefault()}
      className="absolute z-20 flex items-center gap-0.5 rounded-card border border-line-strong bg-raised p-[3px] shadow-[0_6px_18px_rgba(0,0,0,0.45)]"
    >
      <button type="button" onClick={() => setMode("explain")} className="h-6 rounded-[5px] border-0 bg-accent px-2.5 text-ui font-semibold text-accent-ink hover:brightness-110">
        Explain
      </button>
      <button type="button" aria-keyshortcuts="Meta+K Control+K" onClick={() => setMode("edit")} className={btn}>
        Edit <span aria-hidden="true" className="ml-1 text-muted">⌘K</span>
      </button>
      <button type="button" aria-keyshortcuts="Meta+L Control+L" onClick={() => setMode("ask")} className={btn}>
        Ask <span aria-hidden="true" className="ml-1 text-muted">⌘L</span>
      </button>
    </div>
  );
}
