import { create } from "zustand";

export type SidebarView = "explorer" | "search";

// Which view the left sidebar shows (the activity rail switches it).
export const useSidebar = create<{ view: SidebarView; setView: (view: SidebarView) => void }>((set) => ({
  view: "explorer",
  setView: (view) => set({ view }),
}));
