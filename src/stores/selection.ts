import { create } from "zustand";
import { useEditor } from "../features/editor/editorStore";

export type Mode = "explain" | "edit" | "ask";

/** Where the selection starts on screen, relative to the editor, for placing the toolbar. */
export interface Anchor {
  top: number;
  left: number;
  height: number;
}

export interface SelectionInput {
  path: string;
  startLine: number;
  endLine: number;
  text: string;
  anchor: Anchor;
}

interface SelectionData {
  /** The live selection in the active editor (null when collapsed or whitespace-only). */
  current: SelectionInput | null;
  /** The selection the assistant panel works on: pinned when an action is chosen, so it
   *  survives the editor selection moving (e.g. clicking into the panel or elsewhere). */
  target: SelectionInput | null;
  mode: Mode | null;
  /** Bumped on every setMode so the panel can switch tabs even when the mode repeats. */
  seq: number;
}

interface SelectionState extends SelectionData {
  set: (sel: SelectionInput | null) => void;
  setMode: (mode: Mode) => void;
}

export const initialSelectionState: SelectionData = { current: null, target: null, mode: null, seq: 0 };

export const useSelection = create<SelectionState>((set, get) => ({
  ...initialSelectionState,

  set: (sel) => set({ current: sel && sel.text.trim() !== "" ? sel : null }),

  setMode: (mode) => {
    const { current, target, seq } = get();
    if (mode !== "ask" && !current) return; // explain and edit need code to act on
    set({ mode, target: current ?? target, seq: seq + 1 });
  },
}));

// Drop selections whose file is gone or no longer in front. The pinned target only goes when
// its tab closes, so an explanation stays readable while you look at another file.
useEditor.subscribe((editor) => {
  const { current, target } = useSelection.getState();
  const isOpen = (path: string) => editor.tabs.some((t) => t.path === path);
  const next: Partial<SelectionData> = {};
  if (current && (!isOpen(current.path) || editor.activePath !== current.path)) next.current = null;
  if (target && !isOpen(target.path)) next.target = null;
  if (Object.keys(next).length > 0) useSelection.setState(next);
});
