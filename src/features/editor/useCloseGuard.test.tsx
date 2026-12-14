import { render } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { initialEditorState, useEditor, type Tab } from "./editorStore";
import { useCloseGuard } from "./useCloseGuard";

type CloseHandler = (event: { preventDefault: () => void }) => void | Promise<void>;
let handler: CloseHandler | null = null;
const unlisten = vi.fn();

vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({
    onCloseRequested: async (h: CloseHandler) => {
      handler = h;
      return unlisten;
    },
  }),
}));

const dirty: Tab = { path: "a.ts", text: "edited", savedText: "saved", mtimeMs: 1, status: "ok" };

function Guard() {
  useCloseGuard();
  return null;
}

async function requestClose() {
  const event = { preventDefault: vi.fn() };
  await handler?.(event);
  return event;
}

beforeEach(() => {
  handler = null;
  unlisten.mockClear();
  useEditor.setState({ ...initialEditorState });
});

describe("useCloseGuard", () => {
  it("lets the window close when nothing is unsaved, without asking", async () => {
    const confirm = vi.spyOn(window, "confirm");
    render(<Guard />);
    await vi.waitFor(() => expect(handler).not.toBeNull());
    const event = await requestClose();
    expect(event.preventDefault).not.toHaveBeenCalled();
    expect(confirm).not.toHaveBeenCalled();
    confirm.mockRestore();
  });

  it("blocks the close when there are unsaved edits and the user declines", async () => {
    useEditor.setState({ tabs: [dirty], activePath: "a.ts" });
    const confirm = vi.spyOn(window, "confirm").mockReturnValue(false);
    render(<Guard />);
    await vi.waitFor(() => expect(handler).not.toBeNull());
    const event = await requestClose();
    expect(confirm).toHaveBeenCalledTimes(1);
    expect(event.preventDefault).toHaveBeenCalledTimes(1);
    confirm.mockRestore();
  });

  it("lets the close through when the user agrees to discard", async () => {
    useEditor.setState({ tabs: [dirty], activePath: "a.ts" });
    const confirm = vi.spyOn(window, "confirm").mockReturnValue(true);
    render(<Guard />);
    await vi.waitFor(() => expect(handler).not.toBeNull());
    const event = await requestClose();
    expect(event.preventDefault).not.toHaveBeenCalled();
    confirm.mockRestore();
  });

  it("checks the edits at the moment of closing, not at mount", async () => {
    const confirm = vi.spyOn(window, "confirm").mockReturnValue(false);
    render(<Guard />);
    await vi.waitFor(() => expect(handler).not.toBeNull());
    useEditor.setState({ tabs: [dirty], activePath: "a.ts" }); // edited after the guard was installed
    const event = await requestClose();
    expect(event.preventDefault).toHaveBeenCalledTimes(1);
    confirm.mockRestore();
  });

  it("stops listening when unmounted", async () => {
    const { unmount } = render(<Guard />);
    await vi.waitFor(() => expect(handler).not.toBeNull());
    unmount();
    await vi.waitFor(() => expect(unlisten).toHaveBeenCalledTimes(1));
  });
});
