import { beforeEach, describe, expect, it } from "vitest";
import { DEFAULT_LAYOUT, LAYOUT_LIMITS, useLayout } from "./layout";

beforeEach(() => {
  localStorage.clear();
  useLayout.setState({ ...DEFAULT_LAYOUT });
});

describe("layout store", () => {
  it("has the mockup's default sizes", () => {
    const s = useLayout.getState();
    expect([s.sidebarWidth, s.assistantWidth, s.bottomHeight]).toEqual([232, 372, 168]);
  });

  it("clamps sizes to limits", () => {
    const { setSize } = useLayout.getState();
    setSize("sidebarWidth", 9999);
    setSize("assistantWidth", 1);
    setSize("bottomHeight", 9999);
    const s = useLayout.getState();
    expect(s.sidebarWidth).toBe(LAYOUT_LIMITS.sidebarWidth.max);
    expect(s.assistantWidth).toBe(LAYOUT_LIMITS.assistantWidth.min);
    expect(s.bottomHeight).toBe(LAYOUT_LIMITS.bottomHeight.max);
  });

  it("persists a change to localStorage", () => {
    useLayout.getState().setSize("sidebarWidth", 300);
    const saved = JSON.parse(localStorage.getItem("njcode.layout") ?? "{}");
    expect(saved.state.sidebarWidth).toBe(300);
  });

  it("restores persisted sizes", async () => {
    localStorage.setItem(
      "njcode.layout",
      JSON.stringify({ state: { sidebarWidth: 300, assistantWidth: 400, bottomHeight: 200 }, version: 0 }),
    );
    await useLayout.persist.rehydrate();
    const s = useLayout.getState();
    expect([s.sidebarWidth, s.assistantWidth, s.bottomHeight]).toEqual([300, 400, 200]);
  });
});
