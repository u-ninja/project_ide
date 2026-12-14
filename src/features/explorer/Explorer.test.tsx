import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { open } from "@tauri-apps/plugin-dialog";
import { dir, fakeBackend, file } from "../../test/fakeBackend";
import { Explorer } from "./Explorer";
import { initialExplorerState, useExplorer } from "./explorerStore";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));

const TREE = {
  "": [dir("src"), file("README.md")],
  src: [file("main.ts", "src/main.ts")],
};

beforeEach(() => {
  vi.clearAllMocks();
  useExplorer.setState({ ...initialExplorerState });
  vi.mocked(open).mockResolvedValue("/work/proj");
});

describe("Explorer", () => {
  it("shows an empty state with an Open Folder button when no project is open", async () => {
    render(<Explorer />);
    expect(screen.getByText("No folder open")).toBeInTheDocument();
    vi.mocked(open).mockResolvedValue(null);
    await userEvent.click(screen.getByRole("button", { name: "Open Folder" }));
    expect(open).toHaveBeenCalledWith({ directory: true, multiple: false });
  });

  it("lists the project root as a tree after opening a folder", async () => {
    fakeBackend(TREE);
    render(<Explorer />);
    await userEvent.click(screen.getByRole("button", { name: "Open Folder" }));
    expect(await screen.findByRole("tree")).toBeInTheDocument();
    expect(screen.getByRole("treeitem", { name: "src" })).toHaveAttribute("aria-expanded", "false");
    expect(screen.getByRole("treeitem", { name: "README.md" })).toBeInTheDocument();
  });

  it("is keyboard navigable: ArrowDown, ArrowRight expands, Enter opens a file", async () => {
    fakeBackend(TREE);
    const onOpenFile = vi.fn();
    render(<Explorer onOpenFile={onOpenFile} />);
    await userEvent.click(screen.getByRole("button", { name: "Open Folder" }));
    const tree = await screen.findByRole("tree");
    tree.focus();
    await userEvent.keyboard("{ArrowDown}"); // focus src
    await userEvent.keyboard("{ArrowRight}"); // expand src
    await screen.findByRole("treeitem", { name: "main.ts" });
    await userEvent.keyboard("{ArrowDown}"); // focus main.ts
    expect(tree).toHaveAttribute("aria-activedescendant", screen.getByRole("treeitem", { name: "main.ts" }).id);
    await userEvent.keyboard("{Enter}");
    expect(onOpenFile).toHaveBeenCalledWith("src/main.ts");
  });

  it("clicking a file opens it and clicking a folder toggles it", async () => {
    fakeBackend(TREE);
    const onOpenFile = vi.fn();
    render(<Explorer onOpenFile={onOpenFile} />);
    await userEvent.click(screen.getByRole("button", { name: "Open Folder" }));
    await userEvent.click(await screen.findByRole("treeitem", { name: "README.md" }));
    expect(onOpenFile).toHaveBeenCalledWith("README.md");
    await userEvent.click(screen.getByRole("treeitem", { name: "src" }));
    expect(await screen.findByRole("treeitem", { name: "main.ts" })).toBeInTheDocument();
  });

  it("draws one indent guide per nesting level and none at the top level", async () => {
    fakeBackend(TREE);
    render(<Explorer />);
    await userEvent.click(screen.getByRole("button", { name: "Open Folder" }));
    await userEvent.click(await screen.findByRole("treeitem", { name: "src" }));
    const nested = await screen.findByRole("treeitem", { name: "main.ts" });
    expect(within(nested).getAllByTestId("indent-guide")).toHaveLength(1);
    expect(within(screen.getByRole("treeitem", { name: "README.md" })).queryAllByTestId("indent-guide")).toHaveLength(0);
  });

  it("marks icons and guides decorative so item names stay clean", async () => {
    fakeBackend(TREE);
    render(<Explorer />);
    await userEvent.click(screen.getByRole("button", { name: "Open Folder" }));
    const row = await screen.findByRole("treeitem", { name: "README.md" });
    expect(within(row).getByTestId("file-icon")).toHaveAttribute("aria-hidden", "true");
    expect(row).toHaveAccessibleName("README.md");
  });

  it("shows the error message when listing fails", async () => {
    fakeBackend({ "": [dir("gone")] });
    render(<Explorer />);
    await userEvent.click(screen.getByRole("button", { name: "Open Folder" }));
    await userEvent.click(await screen.findByRole("treeitem", { name: "gone" }));
    expect(await screen.findByRole("alert")).toHaveTextContent(/not found/i);
  });
});
