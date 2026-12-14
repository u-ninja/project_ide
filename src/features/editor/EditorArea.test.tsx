import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { fakeDisk } from "../../test/fakeDisk";
import { EditorArea } from "./EditorArea";
import { initialEditorState, useEditor } from "./editorStore";
import { disposeModel } from "./models";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("./models", () => ({ disposeModel: vi.fn() }));
// The diff view is Monaco too; a stand-in shows both sides as text.
vi.mock("./DiffViewer", () => ({
  DiffViewer: (p: { original: string; modified: string }) => (
    <div data-testid="diff">
      <pre aria-label="on disk">{p.original}</pre>
      <pre aria-label="your edits">{p.modified}</pre>
    </div>
  ),
}));
// Monaco needs a real browser; the area is tested against a plain textarea stand-in.
vi.mock("./MonacoEditor", () => ({
  MonacoEditor: (p: { path: string; value: string; onChange: (t: string) => void; reveal?: { line: number; nonce: number } | null }) => (
    <textarea
      aria-label={`editor ${p.path}`}
      data-reveal={p.reveal ? `${p.reveal.line}#${p.reveal.nonce}` : ""}
      value={p.value}
      onChange={(e) => p.onChange(e.target.value)}
    />
  ),
}));

const ed = () => useEditor.getState();

beforeEach(() => {
  vi.clearAllMocks();
  useEditor.setState({ ...initialEditorState });
});

describe("EditorArea", () => {
  it("shows an empty state when no file is open", () => {
    render(<EditorArea />);
    expect(screen.getByText("No file open")).toBeInTheDocument();
  });

  it("renders a tab per open file and a breadcrumb for the active one", async () => {
    fakeDisk({ "src/a.ts": "a", "b.ts": "b" });
    await ed().openFile("src/a.ts");
    await ed().openFile("b.ts");
    render(<EditorArea />);
    expect(screen.getAllByRole("tab").map((t) => t.textContent)).toEqual(
      expect.arrayContaining([expect.stringContaining("a.ts"), expect.stringContaining("b.ts")]),
    );
    expect(screen.getByRole("tab", { name: /b\.ts/ })).toHaveAttribute("aria-selected", "true");
    expect(screen.getByRole("navigation", { name: "Breadcrumb" })).toHaveTextContent("b.ts");
    await userEvent.click(screen.getByRole("tab", { name: /a\.ts/ }));
    expect(screen.getByRole("navigation", { name: "Breadcrumb" })).toHaveTextContent("src");
    expect(screen.getByRole("navigation", { name: "Breadcrumb" })).toHaveTextContent("a.ts");
  });

  it("marks a modified tab as unsaved and saves with Cmd+S", async () => {
    const d = fakeDisk({ "a.ts": "old" });
    await ed().openFile("a.ts");
    render(<EditorArea />);
    const box = screen.getByLabelText("editor a.ts");
    await userEvent.type(box, "!");
    expect(within(screen.getByRole("tab", { name: /a\.ts/ })).getByLabelText("Unsaved changes")).toBeInTheDocument();
    await userEvent.keyboard("{Meta>}s{/Meta}");
    expect(d.disk.get("a.ts")?.text).toBe("old!");
    expect(within(screen.getByRole("tab", { name: /a\.ts/ })).queryByLabelText("Unsaved changes")).toBeNull();
  });

  it("closing a clean tab closes it; closing a dirty one asks first", async () => {
    fakeDisk({ "a.ts": "a", "b.ts": "b" });
    await ed().openFile("a.ts");
    await ed().openFile("b.ts");
    ed().setContent("b.ts", "changed");
    const confirm = vi.spyOn(window, "confirm").mockReturnValue(false);
    render(<EditorArea />);
    await userEvent.click(screen.getByRole("button", { name: "Close b.ts" }));
    expect(confirm).toHaveBeenCalledTimes(1);
    expect(ed().tabs.map((t) => t.path)).toContain("b.ts"); // declined
    confirm.mockReturnValue(true);
    await userEvent.click(screen.getByRole("button", { name: "Close b.ts" }));
    expect(ed().tabs.map((t) => t.path)).toEqual(["a.ts"]);
    await userEvent.click(screen.getByRole("button", { name: "Close a.ts" }));
    expect(confirm).toHaveBeenCalledTimes(2); // clean tab: no prompt
    expect(ed().tabs).toHaveLength(0);
    confirm.mockRestore();
  });

  it("shows a conflict bar after a refused save and lets the user reload or overwrite", async () => {
    const d = fakeDisk({ "a.ts": "old" });
    await ed().openFile("a.ts");
    ed().setContent("a.ts", "mine");
    d.externalEdit("a.ts", "theirs");
    await ed().save("a.ts");
    render(<EditorArea />);
    const bar = screen.getByRole("alert");
    expect(bar).toHaveTextContent(/changed on disk/i);
    await userEvent.click(within(bar).getByRole("button", { name: "Reload from disk" }));
    expect(ed().tabs[0]).toMatchObject({ text: "theirs", status: "ok" });
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("Compare shows the disk version beside the user's edits, read-only, with the way out intact", async () => {
    const d = fakeDisk({ "a.ts": "old" });
    await ed().openFile("a.ts");
    ed().setContent("a.ts", "mine");
    d.externalEdit("a.ts", "theirs");
    await ed().save("a.ts");
    render(<EditorArea />);
    await userEvent.click(within(screen.getByRole("alert")).getByRole("button", { name: "Compare" }));
    expect(await screen.findByTestId("diff")).toBeInTheDocument();
    expect(screen.getByLabelText("on disk")).toHaveTextContent("theirs");
    expect(screen.getByLabelText("your edits")).toHaveTextContent("mine");
    expect(screen.queryByLabelText("editor a.ts")).toBeNull();
    // nothing was decided by looking
    expect(d.disk.get("a.ts")?.text).toBe("theirs");
    expect(ed().tabs[0]).toMatchObject({ text: "mine", status: "stale" });

    await userEvent.click(screen.getByRole("button", { name: "Back to editing" }));
    expect(screen.getByLabelText("editor a.ts")).toBeInTheDocument();
    expect(screen.queryByTestId("diff")).toBeNull();
  });

  it("Overwrite from the compare view writes the user's text and returns to the editor", async () => {
    const d = fakeDisk({ "a.ts": "old" });
    await ed().openFile("a.ts");
    ed().setContent("a.ts", "mine");
    d.externalEdit("a.ts", "theirs");
    await ed().save("a.ts");
    render(<EditorArea />);
    await userEvent.click(screen.getByRole("button", { name: "Compare" }));
    await userEvent.click(await screen.findByRole("button", { name: "Overwrite" }));
    expect(d.disk.get("a.ts")?.text).toBe("mine");
    expect(screen.queryByTestId("diff")).toBeNull();
    expect(screen.getByLabelText("editor a.ts")).toBeInTheDocument();
  });

  it("Compare on a deleted file says the file is gone", async () => {
    const d = fakeDisk({ "a.ts": "old" });
    await ed().openFile("a.ts");
    ed().setContent("a.ts", "mine");
    d.externalDelete("a.ts");
    await ed().save("a.ts");
    render(<EditorArea />);
    await userEvent.click(screen.getByRole("button", { name: "Compare" }));
    expect(await screen.findByText(/deleted on disk/i, { selector: "[data-testid=compare-note]" })).toBeInTheDocument();
    expect(screen.getByLabelText("your edits")).toHaveTextContent("mine");
  });

  it("passes a pending reveal to the editor only when it belongs to the file on screen", async () => {
    fakeDisk({ "a.ts": "a", "b.ts": "b" });
    await ed().openFile("a.ts");
    await ed().openFileAt("b.ts", 7);
    render(<EditorArea />);
    expect(screen.getByLabelText("editor b.ts").getAttribute("data-reveal")).toMatch(/^7#\d+$/);
    act(() => ed().setActive("a.ts"));
    expect(screen.getByLabelText("editor a.ts")).toHaveAttribute("data-reveal", "");
  });

  it("closing a tab disposes its Monaco model so discarded edits cannot come back", async () => {
    fakeDisk({ "a.ts": "a", "b.ts": "b" });
    await ed().openFile("a.ts");
    await ed().openFile("b.ts");
    render(<EditorArea />);
    expect(disposeModel).not.toHaveBeenCalled();
    act(() => {
      ed().closeTab("b.ts");
    });
    expect(disposeModel).toHaveBeenCalledWith("b.ts");
    expect(disposeModel).not.toHaveBeenCalledWith("a.ts");
  });

  it("closeAll (opening another project) disposes every model", async () => {
    fakeDisk({ "a.ts": "a", "b.ts": "b" });
    await ed().openFile("a.ts");
    await ed().openFile("b.ts");
    render(<EditorArea />);
    act(() => ed().closeAll());
    expect(disposeModel).toHaveBeenCalledWith("a.ts");
    expect(disposeModel).toHaveBeenCalledWith("b.ts");
  });

  it("shows the reason instead of an editor for a file that cannot be opened", async () => {
    fakeDisk({ "img.bin": "x" });
    await ed().openFile("img.bin");
    render(<EditorArea />);
    expect(screen.getByRole("alert")).toHaveTextContent(/not text/i);
    expect(screen.queryByLabelText("editor img.bin")).toBeNull();
  });
});
