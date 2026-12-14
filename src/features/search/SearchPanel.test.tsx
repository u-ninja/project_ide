import { act, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { initialEditorState, useEditor } from "../editor/editorStore";
import { SearchPanel } from "./SearchPanel";
import { resetSearch, useSearch } from "./searchStore";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

const m = (relPath: string, line: number, preview: string, matchStart: number, matchLen: number) => ({ relPath, line, column: matchStart + 1, preview, matchStart, matchLen });
const openFileAt = vi.fn(async () => {});

function showText(items: ReturnType<typeof m>[], truncated = false) {
  act(() => useSearch.setState({ query: "needle", mode: "text", text: { items, truncated }, searching: false, error: null }));
}

beforeEach(() => {
  vi.clearAllMocks();
  resetSearch();
  useEditor.setState({ ...initialEditorState, openFileAt });
});

describe("SearchPanel", () => {
  it("explains what to do before anything is typed", () => {
    render(<SearchPanel />);
    expect(screen.getByRole("textbox", { name: "Search" })).toBeInTheDocument();
    expect(screen.getByText(/type to search/i)).toBeInTheDocument();
  });

  it("groups text results by file with line numbers and highlights the match", () => {
    render(<SearchPanel />);
    showText([m("src/a.ts", 3, "const needle = 1;", 6, 6), m("src/a.ts", 9, "needle()", 0, 6), m("b.ts", 1, "// needle", 3, 6)]);
    expect(screen.getByRole("heading", { name: "src/a.ts" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "b.ts" })).toBeInTheDocument();
    expect(screen.getAllByRole("button", { name: /needle/ })).toHaveLength(3);
    const first = screen.getAllByRole("button", { name: /needle/ })[0];
    expect(within(first).getByText("needle").tagName).toBe("MARK");
    expect(within(first).getByText("3")).toBeInTheDocument();
    expect(screen.getByText(/3 results in 2 files/)).toBeInTheDocument();
  });

  it("clicking a result opens the file at that line", async () => {
    render(<SearchPanel />);
    showText([m("src/a.ts", 3, "const needle = 1;", 6, 6)]);
    await userEvent.click(screen.getByRole("button", { name: /needle/ }));
    expect(openFileAt).toHaveBeenCalledWith("src/a.ts", 3);
  });

  it("ArrowDown from the input reaches the first result and Enter opens it", async () => {
    render(<SearchPanel />);
    showText([m("a.ts", 5, "needle one", 0, 6), m("a.ts", 8, "needle two", 0, 6)]);
    screen.getByRole("textbox", { name: "Search" }).focus();
    await userEvent.keyboard("{ArrowDown}");
    expect(screen.getAllByRole("button", { name: /needle/ })[0]).toHaveFocus();
    await userEvent.keyboard("{ArrowDown}");
    expect(screen.getAllByRole("button", { name: /needle/ })[1]).toHaveFocus();
    await userEvent.keyboard("{Enter}");
    expect(openFileAt).toHaveBeenCalledWith("a.ts", 8);
    await userEvent.keyboard("{ArrowUp}{ArrowUp}");
    expect(screen.getByRole("textbox", { name: "Search" })).toHaveFocus();
  });

  it("says when results were cut off, when there are none, and when something failed", () => {
    render(<SearchPanel />);
    showText([m("a.ts", 1, "needle", 0, 6)], true);
    expect(screen.getByText(/showing the first/i)).toBeInTheDocument();
    showText([]);
    expect(screen.getByText(/no results for/i)).toHaveTextContent("needle");
    act(() => useSearch.setState({ text: null, error: "Invalid regular expression: x" }));
    expect(screen.getByRole("alert")).toHaveTextContent("Invalid regular expression");
  });

  it("shows a searching state", () => {
    render(<SearchPanel />);
    act(() => useSearch.setState({ query: "needle", searching: true }));
    expect(screen.getByText(/searching/i)).toBeInTheDocument();
  });

  it("option and mode controls report their state", async () => {
    render(<SearchPanel />);
    const matchCase = screen.getByRole("button", { name: "Match case" });
    expect(matchCase).toHaveAttribute("aria-pressed", "false");
    await userEvent.click(matchCase);
    expect(useSearch.getState().opts.caseSensitive).toBe(true);
    expect(screen.getByRole("button", { name: "Match case" })).toHaveAttribute("aria-pressed", "true");
    await userEvent.click(screen.getByRole("tab", { name: "Symbols" }));
    expect(useSearch.getState().mode).toBe("symbols");
    expect(screen.queryByRole("button", { name: "Match case" })).toBeNull();
  });

  it("symbol results show name, kind and location and open at the declaration", async () => {
    render(<SearchPanel />);
    act(() => useSearch.setState({ query: "repo", mode: "symbols", text: null, symbols: { items: [{ name: "Repository", kind: "class", relPath: "src/repo.ts", line: 12 }], truncated: false } }));
    const row = screen.getByRole("button", { name: /Repository/ });
    expect(row).toHaveTextContent("class");
    expect(row).toHaveTextContent("src/repo.ts:12");
    await userEvent.click(row);
    expect(openFileAt).toHaveBeenCalledWith("src/repo.ts", 12);
  });
});
