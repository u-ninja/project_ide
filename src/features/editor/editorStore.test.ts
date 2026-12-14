import { beforeEach, describe, expect, it, vi } from "vitest";
import { fakeDisk } from "../../test/fakeDisk";
import { initialEditorState, isDirty, useEditor } from "./editorStore";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

const ed = () => useEditor.getState();
const tab = (path: string) => ed().tabs.find((t) => t.path === path)!;

beforeEach(() => {
  vi.clearAllMocks();
  useEditor.setState({ ...initialEditorState });
});

describe("editor store: opening", () => {
  it("opens a file into an active tab with its text and mtime", async () => {
    fakeDisk({ "a.ts": "const a = 1;" });
    await ed().openFile("a.ts");
    expect(ed().activePath).toBe("a.ts");
    expect(tab("a.ts")).toMatchObject({ text: "const a = 1;", savedText: "const a = 1;", mtimeMs: 1000, status: "ok" });
  });

  it("opening the same file twice focuses the existing tab without re-reading", async () => {
    const d = fakeDisk({ "a.ts": "a", "b.ts": "b" });
    await ed().openFile("a.ts");
    await ed().openFile("b.ts");
    await ed().openFile("a.ts");
    expect(ed().tabs.map((t) => t.path)).toEqual(["a.ts", "b.ts"]);
    expect(ed().activePath).toBe("a.ts");
    expect(d.calls.filter((c) => c.cmd === "read_file" && c.args.rel === "a.ts")).toHaveLength(1);
  });

  it("binary and too-large files open an error tab instead of throwing", async () => {
    fakeDisk({ "img.bin": "x", "big.txt": "x" });
    await ed().openFile("img.bin");
    await ed().openFile("big.txt");
    expect(tab("img.bin")).toMatchObject({ status: "error" });
    expect(tab("img.bin").error).toMatch(/not text/i);
    expect(tab("big.txt").error).toMatch(/too large/i);
    expect(isDirty(tab("big.txt"))).toBe(false);
  });
});

describe("editor store: editing and saving", () => {
  it("setContent marks the tab dirty and save clears it, sending the mtime it read", async () => {
    const d = fakeDisk({ "a.ts": "old" });
    await ed().openFile("a.ts");
    ed().setContent("a.ts", "new");
    expect(isDirty(tab("a.ts"))).toBe(true);
    await ed().save("a.ts");
    expect(isDirty(tab("a.ts"))).toBe(false);
    expect(tab("a.ts").mtimeMs).toBe(1001);
    expect(d.disk.get("a.ts")?.text).toBe("new");
    expect(d.calls.find((c) => c.cmd === "write_file")?.args).toMatchObject({ rel: "a.ts", expectedMtimeMs: 1000 });
  });

  it("two saves in a row work (the second uses the new mtime)", async () => {
    const d = fakeDisk({ "a.ts": "old" });
    await ed().openFile("a.ts");
    ed().setContent("a.ts", "one");
    await ed().save("a.ts");
    ed().setContent("a.ts", "two");
    await ed().save("a.ts");
    expect(d.disk.get("a.ts")?.text).toBe("two");
    expect(tab("a.ts").status).toBe("ok");
  });

  it("save refuses when the disk changed, keeps the buffer and flags a conflict", async () => {
    const d = fakeDisk({ "a.ts": "old" });
    await ed().openFile("a.ts");
    ed().setContent("a.ts", "mine");
    d.externalEdit("a.ts", "theirs");
    await ed().save("a.ts");
    expect(tab("a.ts")).toMatchObject({ status: "stale", text: "mine" });
    expect(d.disk.get("a.ts")?.text).toBe("theirs"); // untouched
  });

  it("save after the file was deleted flags a conflict and does not recreate it", async () => {
    const d = fakeDisk({ "a.ts": "old" });
    await ed().openFile("a.ts");
    ed().setContent("a.ts", "mine");
    d.externalDelete("a.ts");
    await ed().save("a.ts");
    expect(tab("a.ts")).toMatchObject({ status: "stale", text: "mine" });
    expect(tab("a.ts").error).toMatch(/deleted|no longer/i);
    expect(d.disk.has("a.ts")).toBe(false);
  });
});

describe("editor store: conflicts", () => {
  it("reload replaces the buffer with what is on disk", async () => {
    const d = fakeDisk({ "a.ts": "old" });
    await ed().openFile("a.ts");
    ed().setContent("a.ts", "mine");
    d.externalEdit("a.ts", "theirs");
    await ed().save("a.ts");
    await ed().resolveConflict("a.ts", "reload");
    expect(tab("a.ts")).toMatchObject({ text: "theirs", savedText: "theirs", status: "ok" });
  });

  it("overwrite writes my buffer over the newer disk content", async () => {
    const d = fakeDisk({ "a.ts": "old" });
    await ed().openFile("a.ts");
    ed().setContent("a.ts", "mine");
    d.externalEdit("a.ts", "theirs");
    await ed().save("a.ts");
    await ed().resolveConflict("a.ts", "overwrite");
    expect(d.disk.get("a.ts")?.text).toBe("mine");
    expect(tab("a.ts")).toMatchObject({ status: "ok" });
    expect(isDirty(tab("a.ts"))).toBe(false);
  });

  it("reload of a deleted file closes the tab", async () => {
    const d = fakeDisk({ "a.ts": "old" });
    await ed().openFile("a.ts");
    ed().setContent("a.ts", "mine");
    d.externalDelete("a.ts");
    await ed().save("a.ts");
    await ed().resolveConflict("a.ts", "reload");
    expect(ed().tabs).toHaveLength(0);
  });
});

describe("editor store: closing", () => {
  it("closing a dirty tab does nothing until discard is confirmed", async () => {
    fakeDisk({ "a.ts": "old" });
    await ed().openFile("a.ts");
    ed().setContent("a.ts", "new");
    expect(ed().closeTab("a.ts")).toBe(false);
    expect(ed().tabs).toHaveLength(1);
    expect(ed().closeTab("a.ts", { discard: true })).toBe(true);
    expect(ed().tabs).toHaveLength(0);
    expect(ed().activePath).toBeNull();
  });

  it("closing the active tab activates its neighbour", async () => {
    fakeDisk({ "a.ts": "a", "b.ts": "b", "c.ts": "c" });
    await ed().openFile("a.ts");
    await ed().openFile("b.ts");
    await ed().openFile("c.ts");
    ed().closeTab("c.ts");
    expect(ed().activePath).toBe("b.ts");
    ed().setActive("a.ts");
    ed().closeTab("a.ts");
    expect(ed().activePath).toBe("b.ts");
  });
});
