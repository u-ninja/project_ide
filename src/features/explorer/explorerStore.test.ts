import { beforeEach, describe, expect, it, vi } from "vitest";
import { open } from "@tauri-apps/plugin-dialog";
import { dir, fakeBackend, file } from "../../test/fakeBackend";
import { initialExplorerState, useExplorer } from "./explorerStore";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));

const TREE = {
  "": [dir("src"), file("README.md")],
  src: [file("main.ts", "src/main.ts"), dir("lib", "src/lib")],
  "src/lib": [file("x.ts", "src/lib/x.ts")],
};

beforeEach(() => {
  vi.clearAllMocks();
  useExplorer.setState({ ...initialExplorerState });
  vi.mocked(open).mockResolvedValue("/work/proj");
});

describe("explorer store", () => {
  it("openFolder opens the project and loads the root listing", async () => {
    fakeBackend(TREE);
    await useExplorer.getState().openFolder();
    const s = useExplorer.getState();
    expect(s.project?.name).toBe("proj");
    expect(s.children[""].map((e) => e.name)).toEqual(["src", "README.md"]);
  });

  it("openFolder does nothing when the dialog is cancelled", async () => {
    const calls = fakeBackend(TREE);
    vi.mocked(open).mockResolvedValue(null);
    await useExplorer.getState().openFolder();
    expect(calls).toHaveLength(0);
    expect(useExplorer.getState().project).toBeNull();
  });

  it("toggle loads children once and caches", async () => {
    const calls = fakeBackend(TREE);
    await useExplorer.getState().openFolder();
    await useExplorer.getState().toggle("src"); // expand: loads
    await useExplorer.getState().toggle("src"); // collapse
    await useExplorer.getState().toggle("src"); // expand again: cached
    const listSrc = calls.filter((c) => c.cmd === "list_dir" && c.args.rel === "src");
    expect(listSrc).toHaveLength(1);
    expect(useExplorer.getState().expanded.has("src")).toBe(true);
  });

  it("openFolder resets expanded state and cached children", async () => {
    fakeBackend(TREE);
    await useExplorer.getState().openFolder();
    await useExplorer.getState().toggle("src");
    await useExplorer.getState().openFolder();
    const s = useExplorer.getState();
    expect(s.expanded.size).toBe(0);
    expect(Object.keys(s.children)).toEqual([""]);
  });

  it("a failed listing sets an error message and leaves the folder collapsed", async () => {
    fakeBackend({ "": [dir("gone")] }); // list_dir "gone" throws notFound
    await useExplorer.getState().openFolder();
    await useExplorer.getState().toggle("gone");
    const s = useExplorer.getState();
    expect(s.error).toMatch(/not found/i);
    expect(s.expanded.has("gone")).toBe(false);
  });
});
