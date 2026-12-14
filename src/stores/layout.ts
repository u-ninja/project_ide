import { create } from "zustand";
import { persist } from "zustand/middleware";

export type LayoutKey = "sidebarWidth" | "assistantWidth" | "bottomHeight";

// Pixel sizes; the shell passes these straight to react-resizable-panels.
export const DEFAULT_LAYOUT: Record<LayoutKey, number> = {
  sidebarWidth: 232,
  assistantWidth: 372,
  bottomHeight: 168,
};

export const LAYOUT_LIMITS: Record<LayoutKey, { min: number; max: number }> = {
  sidebarWidth: { min: 160, max: 480 },
  assistantWidth: { min: 280, max: 560 },
  bottomHeight: { min: 100, max: 400 },
};

type LayoutState = Record<LayoutKey, number> & {
  setSize: (key: LayoutKey, px: number) => void;
};

export const useLayout = create<LayoutState>()(
  persist(
    (set) => ({
      ...DEFAULT_LAYOUT,
      setSize: (key, px) => {
        const { min, max } = LAYOUT_LIMITS[key];
        set({ [key]: Math.min(max, Math.max(min, Math.round(px))) });
      },
    }),
    {
      name: "njcode.layout",
      // Persist only the sizes, not the setter function.
      partialize: (s) => ({
        sidebarWidth: s.sidebarWidth,
        assistantWidth: s.assistantWidth,
        bottomHeight: s.bottomHeight,
      }),
    },
  ),
);
