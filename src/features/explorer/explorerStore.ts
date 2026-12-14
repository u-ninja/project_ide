import { open } from "@tauri-apps/plugin-dialog";
import { create } from "zustand";
import { api, fsErrorMessage } from "../../lib/api";
import type { DirEntry, ProjectInfo } from "../../types/fs";

interface ExplorerData {
  project: ProjectInfo | null;
  /** Folder listings keyed by relative path; "" is the project root. Loaded lazily, cached. */
  children: Record<string, DirEntry[]>;
  expanded: Set<string>;
  error: string | null;
}

interface ExplorerState extends ExplorerData {
  openFolder: () => Promise<void>;
  toggle: (rel: string) => Promise<void>;
}

export const initialExplorerState: ExplorerData = {
  project: null,
  children: {},
  expanded: new Set(),
  error: null,
};

export const useExplorer = create<ExplorerState>((set, get) => ({
  ...initialExplorerState,

  openFolder: async () => {
    try {
      const picked = await open({ directory: true, multiple: false });
      if (typeof picked !== "string") return; // dialog cancelled
      const project = await api.openProject(picked);
      const root = await api.listDir("");
      set({ project, children: { "": root }, expanded: new Set(), error: null });
    } catch (e) {
      set({ error: fsErrorMessage(e) });
    }
  },

  toggle: async (rel) => {
    const { expanded, children } = get();
    if (expanded.has(rel)) {
      const next = new Set(expanded);
      next.delete(rel);
      set({ expanded: next });
      return;
    }
    try {
      if (!children[rel]) {
        const entries = await api.listDir(rel);
        set((s) => ({ children: { ...s.children, [rel]: entries } }));
      }
      set((s) => ({ expanded: new Set(s.expanded).add(rel), error: null }));
    } catch (e) {
      set({ error: fsErrorMessage(e) });
    }
  },
}));

export interface Row {
  entry: DirEntry;
  depth: number;
}

/** Flattens the loaded tree into the rows currently visible (expanded folders only). */
export function visibleRows(children: Record<string, DirEntry[]>, expanded: Set<string>): Row[] {
  const out: Row[] = [];
  const walk = (rel: string, depth: number) => {
    for (const entry of children[rel] ?? []) {
      out.push({ entry, depth });
      if (entry.isDir && expanded.has(entry.relPath)) walk(entry.relPath, depth + 1);
    }
  };
  walk("", 0);
  return out;
}
