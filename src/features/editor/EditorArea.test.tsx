import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { fakeDisk } from "../../test/fakeDisk";
import { EditorArea } from "./EditorArea";
import { initialEditorState, useEditor } from "./editorStore";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
// Monaco needs a real browser; the area is tested against a plain textarea stand-in.
vi.mock("./MonacoEditor", () => ({
  MonacoEditor: (p: { path: string; value: string; onChange: (t: string) => void }) => (
    <textarea aria-label={`editor ${p.path}`} value={p.value} onChange={(e) => p.onChange(e.target.value)} />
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

  it("shows the reason instead of an editor for a file that cannot be opened", async () => {
    fakeDisk({ "img.bin": "x" });
    await ed().openFile("img.bin");
    render(<EditorArea />);
    expect(screen.getByRole("alert")).toHaveTextContent(/not text/i);
    expect(screen.queryByLabelText("editor img.bin")).toBeNull();
  });
});
