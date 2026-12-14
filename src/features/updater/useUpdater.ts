import { relaunch } from "@tauri-apps/plugin-process";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { create } from "zustand";
import { isDirty, useEditor } from "../editor/editorStore";

export interface UpdateInfo {
  version: string;
  notes: string;
}

interface UpdaterData {
  status: "idle" | "checking" | "available" | "downloading" | "uptodate" | "error";
  update: UpdateInfo | null;
  /** 0..1 while downloading; stays 0 when the server does not report a size. */
  progress: number;
  error: string | null;
}

interface UpdaterState extends UpdaterData {
  /** manual = the user asked; failures and "up to date" are shown. A launch check stays silent. */
  check: (manual?: boolean) => Promise<void>;
  install: () => Promise<void>;
  /** "Later": forget this update for the session. */
  dismiss: () => void;
}

export const initialUpdaterState: UpdaterData = { status: "idle", update: null, progress: 0, error: null };

// The plugin's Update handle is not plain data, so it lives outside the store.
let pending: Update | null = null;

export const useUpdater = create<UpdaterState>((set) => ({
  ...initialUpdaterState,

  check: async (manual = false) => {
    set({ status: "checking", error: null });
    try {
      const found = await check();
      if (!found) {
        pending = null;
        set({ status: manual ? "uptodate" : "idle", update: null });
        return;
      }
      pending = found;
      set({ status: "available", update: { version: found.version, notes: found.body ?? "" } });
    } catch {
      set(manual ? { status: "error", error: "Couldn't check for updates" } : { status: "idle" });
    }
  },

  install: async () => {
    if (!pending) return;
    // Relaunching drops every open buffer, so unsaved edits need an explicit yes.
    const unsaved = useEditor.getState().tabs.filter(isDirty).length;
    if (unsaved > 0 && !window.confirm(`Installing the update restarts Ninja Code and discards unsaved changes in ${unsaved} file(s). Install anyway?`)) {
      return; // the update stays on offer
    }
    set({ status: "downloading", progress: 0, error: null });
    let total = 0;
    let downloaded = 0;
    try {
      // The plugin downloads, verifies the signature against the public key in the app's
      // config, and installs. A bundle that fails verification throws here.
      await pending.downloadAndInstall((event) => {
        if (event.event === "Started") {
          total = event.data.contentLength ?? 0;
        } else if (event.event === "Progress") {
          downloaded += event.data.chunkLength;
          if (total > 0) set({ progress: Math.min(1, downloaded / total) });
        } else {
          set({ progress: 1 });
        }
      });
      await relaunch();
    } catch {
      set({ status: "error", error: "The update could not be installed" });
    }
  },

  dismiss: () => {
    pending = null;
    set({ ...initialUpdaterState });
  },
}));
