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
  /** Set while the user is looking at the disk version next to their edits (stale tabs only). */
  compare?: { diskText: string; deleted: boolean };
}

export const isDirty = (t: Tab) => t.text !== t.savedText;

interface EditorData {
  tabs: Tab[];
  activePath: string | null;
  /** A request to scroll a file to a line (search results, "Used by"). `nonce` makes a repeat of the same request a new one. */
  reveal: { path: string; line: number; nonce: number } | null;
}

interface EditorState extends EditorData {
  openFile: (rel: string) => Promise<void>;
  /** Opens (or focuses) the file and asks the editor to reveal a 1-based line. */
  openFileAt: (rel: string, line: number) => Promise<void>;
  setActive: (rel: string) => void;
  setContent: (rel: string, text: string) => void;
  save: (rel: string) => Promise<void>;
  resolveConflict: (rel: string, choice: "overwrite" | "reload") => Promise<void>;
  /** Loads the disk version next to the buffer. Changes neither the buffer nor the disk. */
  openCompare: (rel: string) => Promise<void>;
  closeCompare: (rel: string) => void;
  /** Returns false (and keeps the tab) when it has unsaved changes and discard was not confirmed. */
  closeTab: (rel: string, opts?: { discard?: boolean }) => boolean;
  /** Drops every tab without asking (the caller has already confirmed, e.g. opening another folder). */
  closeAll: () => void;
}

export const initialEditorState: EditorData = { tabs: [], activePath: null, reveal: null };

export const useEditor = create<EditorState>((set, get) => {
  const find = (rel: string) => get().tabs.find((t) => t.path === rel);
  const patch = (rel: string, change: Partial<Tab>) =>
    set((s) => ({ tabs: s.tabs.map((t) => (t.path === rel ? { ...t, ...change } : t)) }));

  // One save in flight per file. Overlapping saves would both send the same old mtime: the
  // second would be refused as a false conflict, or land out of order and leave an older
  // snapshot on disk while the tab looks clean. Each queued save reads the tab when it runs.
  const saves = new Map<string, Promise<void>>();

  async function doSave(rel: string) {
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
  }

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

    openFileAt: async (rel, line) => {
      await get().openFile(rel);
      set((s) => ({ reveal: { path: rel, line, nonce: (s.reveal?.nonce ?? 0) + 1 } }));
    },

    setActive: (rel) => set({ activePath: rel }),

    setContent: (rel, text) => patch(rel, { text }),

    save: (rel) => {
      const next = (saves.get(rel) ?? Promise.resolve()).then(() => doSave(rel));
      saves.set(rel, next);
      void next.finally(() => {
        if (saves.get(rel) === next) saves.delete(rel);
      });
      return next;
    },

    resolveConflict: async (rel, choice) => {
      const tab = find(rel);
      if (!tab) return;
      try {
        if (choice === "overwrite") {
          const mtimeMs = await api.writeFile(rel, tab.text, null); // null = confirmed overwrite
          patch(rel, { savedText: tab.text, mtimeMs, status: "ok", error: undefined, compare: undefined });
        } else {
          const f = await api.readFile(rel);
          patch(rel, { text: f.text, savedText: f.text, mtimeMs: f.mtimeMs, status: "ok", error: undefined, compare: undefined });
        }
      } catch (e) {
        if (choice === "reload" && isFsError(e) && e.kind === "notFound") {
          get().closeTab(rel, { discard: true }); // nothing on disk to reload
        } else {
          patch(rel, { error: fsErrorMessage(e) });
        }
      }
    },

    openCompare: async (rel) => {
      if (!find(rel)) return;
      try {
        const f = await api.readFile(rel);
        patch(rel, { compare: { diskText: f.text, deleted: false } });
      } catch (e) {
        if (isFsError(e) && e.kind === "notFound") patch(rel, { compare: { diskText: "", deleted: true } });
        else patch(rel, { error: fsErrorMessage(e) });
      }
    },

    closeCompare: (rel) => patch(rel, { compare: undefined }),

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

    closeAll: () => set({ tabs: [], activePath: null, reveal: null }),
  };
});
