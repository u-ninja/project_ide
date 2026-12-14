import { beforeEach, describe, expect, it, vi } from "vitest";
import { initialEditorState, useEditor } from "../features/editor/editorStore";
import { fakeDisk } from "../test/fakeDisk";
import { initialSelectionState, useSelection, type SelectionInput } from "./selection";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

const sel = (over: Partial<SelectionInput> = {}): SelectionInput => ({
  path: "a.ts",
  startLine: 2,
  endLine: 4,
  text: "const a = 1;",
  anchor: { top: 100, left: 40, height: 20 },
  ...over,
});

beforeEach(() => {
  vi.clearAllMocks();
  useEditor.setState({ ...initialEditorState });
  useSelection.setState({ ...initialSelectionState });
});

describe("selection store", () => {
  it("collapsed or whitespace-only selections are not current", () => {
    useSelection.getState().set(sel({ text: "" }));
    expect(useSelection.getState().current).toBeNull();
    useSelection.getState().set(sel({ text: "  \n\t " }));
    expect(useSelection.getState().current).toBeNull();
    useSelection.getState().set(sel());
    expect(useSelection.getState().current).toMatchObject({ path: "a.ts", startLine: 2, endLine: 4 });
  });

  it("set(null) clears the current selection", () => {
    useSelection.getState().set(sel());
    useSelection.getState().set(null);
    expect(useSelection.getState().current).toBeNull();
  });

  it("setMode pins the target so the panel keeps its selection when the editor selection moves", () => {
    useSelection.getState().set(sel());
    useSelection.getState().setMode("explain");
    useSelection.getState().set(sel({ startLine: 10, endLine: 12, text: "other" }));
    const s = useSelection.getState();
    expect(s.mode).toBe("explain");
    expect(s.target).toMatchObject({ startLine: 2, endLine: 4 });
    expect(s.current).toMatchObject({ startLine: 10 });
  });

  it("edit and ask modes pin the target as well", () => {
    useSelection.getState().set(sel());
    useSelection.getState().setMode("edit");
    expect(useSelection.getState().target).not.toBeNull();
    expect(useSelection.getState().mode).toBe("edit");
  });

  it("ask works without a selection (general question)", () => {
    useSelection.getState().setMode("ask");
    expect(useSelection.getState()).toMatchObject({ mode: "ask", target: null });
  });

  it("explain and edit need a selection", () => {
    useSelection.getState().setMode("explain");
    expect(useSelection.getState().mode).toBeNull();
  });

  it("selection and target clear when their tab closes", async () => {
    fakeDisk({ "a.ts": "x" });
    await useEditor.getState().openFile("a.ts");
    useSelection.getState().set(sel());
    useSelection.getState().setMode("explain");
    useEditor.getState().closeTab("a.ts");
    expect(useSelection.getState().current).toBeNull();
    expect(useSelection.getState().target).toBeNull();
  });

  it("the live selection clears when another tab becomes active, the pinned target stays", async () => {
    fakeDisk({ "a.ts": "x", "b.ts": "y" });
    await useEditor.getState().openFile("a.ts");
    await useEditor.getState().openFile("b.ts");
    useEditor.getState().setActive("a.ts");
    useSelection.getState().set(sel());
    useSelection.getState().setMode("explain");
    useEditor.getState().setActive("b.ts");
    expect(useSelection.getState().current).toBeNull();
    expect(useSelection.getState().target).toMatchObject({ path: "a.ts" });
  });
});
