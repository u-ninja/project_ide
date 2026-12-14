import { create } from "zustand";
import { api, fsErrorMessage, isFsError } from "../../lib/api";

export interface Tab {
  path: string;
  /** What the editor currently holds. */
  text: string;
  /** What is on disk as far as we know (text at open, or at the last successful save). */
  savedText: string;
  /** Modified-time seen at open/save; sent with every save so Rust can detect outside changes. */
  mtimeMs: number | null;
  /** ok = normal; stale = a save was refused (disk changed or file deleted); error = could not open. */
  status: "ok" | "stale" | "error";
  error?: string;
}

export const isDirty = (t: Tab) => t.text !== t.savedText;

interface EditorData {
  tabs: Tab[];
  activePath: string | null;
}

interface EditorState extends EditorData {
  openFile: (rel: string) => Promise<void>;
  setActive: (rel: string) => void;
  setContent: (rel: string, text: string) => void;
  save: (rel: string) => Promise<void>;
  resolveConflict: (rel: string, choice: "overwrite" | "reload") => Promise<void>;
  /** Returns false (and keeps the tab) when it has unsaved changes and discard was not confirmed. */
  closeTab: (rel: string, opts?: { discard?: boolean }) => boolean;
}

export const initialEditorState: EditorData = { tabs: [], activePath: null };

export const useEditor = create<EditorState>((set, get) => {
  const find = (rel: string) => get().tabs.find((t) => t.path === rel);
  const patch = (rel: string, change: Partial<Tab>) =>
    set((s) => ({ tabs: s.tabs.map((t) => (t.path === rel ? { ...t, ...change } : t)) }));

  return {
    ...initialEditorState,

    openFile: async (rel) => {
      if (find(rel)) {
        set({ activePath: rel });
        return;
      }
      let tab: Tab;
      try {
        const f = await api.readFile(rel);
        tab = { path: rel, text: f.text, savedText: f.text, mtimeMs: f.mtimeMs, status: "ok" };
      } catch (e) {
        // Binary, too large, vanished: show the reason in a tab instead of failing silently.
        tab = { path: rel, text: "", savedText: "", mtimeMs: null, status: "error", error: fsErrorMessage(e) };
      }
      set((s) => ({ tabs: [...s.tabs, tab], activePath: rel }));
    },

    setActive: (rel) => set({ activePath: rel }),

    setContent: (rel, text) => patch(rel, { text }),

    save: async (rel) => {
      const tab = find(rel);
      if (!tab || tab.status === "error") return;
      const text = tab.text; // snapshot: typing while the save runs stays dirty
      try {
        const mtimeMs = await api.writeFile(rel, text, tab.mtimeMs);
        patch(rel, { savedText: text, mtimeMs, status: "ok", error: undefined });
      } catch (e) {
        if (isFsError(e) && e.kind === "stale") {
          patch(rel, { status: "stale", error: fsErrorMessage(e) });
        } else if (isFsError(e) && e.kind === "notFound") {
          patch(rel, { status: "stale", error: "The file was deleted on disk" });
        } else {
          patch(rel, { error: fsErrorMessage(e) }); // keep editing; the message shows in a bar
        }
      }
    },

    resolveConflict: async (rel, choice) => {
      const tab = find(rel);
      if (!tab) return;
      try {
        if (choice === "overwrite") {
          const mtimeMs = await api.writeFile(rel, tab.text, null); // null = confirmed overwrite
          patch(rel, { savedText: tab.text, mtimeMs, status: "ok", error: undefined });
        } else {
          const f = await api.readFile(rel);
          patch(rel, { text: f.text, savedText: f.text, mtimeMs: f.mtimeMs, status: "ok", error: undefined });
        }
      } catch (e) {
        if (choice === "reload" && isFsError(e) && e.kind === "notFound") {
          get().closeTab(rel, { discard: true }); // nothing on disk to reload
        } else {
          patch(rel, { error: fsErrorMessage(e) });
        }
      }
    },

    closeTab: (rel, opts) => {
      const { tabs, activePath } = get();
      const i = tabs.findIndex((t) => t.path === rel);
      if (i < 0) return true;
      if (isDirty(tabs[i]) && !opts?.discard) return false;
      const remaining = tabs.filter((t) => t.path !== rel);
      const nextActive =
        activePath === rel ? (tabs[i - 1]?.path ?? tabs[i + 1]?.path ?? null) : activePath;
      set({ tabs: remaining, activePath: nextActive });
      return true;
    },
  };
});
