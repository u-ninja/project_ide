import { relaunch } from "@tauri-apps/plugin-process";
import { check } from "@tauri-apps/plugin-updater";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { initialEditorState, useEditor, type Tab } from "../editor/editorStore";
import { initialUpdaterState, useUpdater } from "./useUpdater";

vi.mock("@tauri-apps/plugin-updater", () => ({ check: vi.fn() }));
vi.mock("@tauri-apps/plugin-process", () => ({ relaunch: vi.fn() }));

const dirtyTab: Tab = { path: "a.ts", text: "edited", savedText: "saved", mtimeMs: 1, status: "ok" };

function offerUpdate() {
  const downloadAndInstall = vi.fn(async () => {});
  vi.mocked(check).mockResolvedValue({ version: "0.2.0", body: "", downloadAndInstall } as never);
  return downloadAndInstall;
}

beforeEach(() => {
  vi.clearAllMocks();
  useUpdater.getState().dismiss();
  useUpdater.setState({ ...initialUpdaterState });
  useEditor.setState({ ...initialEditorState });
});

describe("installing an update with unsaved edits", () => {
  it("asks first, and declining keeps the update waiting without downloading or restarting", async () => {
    const download = offerUpdate();
    useEditor.setState({ tabs: [dirtyTab], activePath: "a.ts" });
    const confirm = vi.spyOn(window, "confirm").mockReturnValue(false);
    await useUpdater.getState().check();
    await useUpdater.getState().install();
    expect(confirm).toHaveBeenCalledTimes(1);
    expect(download).not.toHaveBeenCalled();
    expect(relaunch).not.toHaveBeenCalled();
    expect(useUpdater.getState().status).toBe("available"); // still offered
    confirm.mockRestore();
  });

  it("proceeds when the user accepts losing the edits", async () => {
    const download = offerUpdate();
    useEditor.setState({ tabs: [dirtyTab], activePath: "a.ts" });
    const confirm = vi.spyOn(window, "confirm").mockReturnValue(true);
    await useUpdater.getState().check();
    await useUpdater.getState().install();
    expect(download).toHaveBeenCalledTimes(1);
    expect(relaunch).toHaveBeenCalledTimes(1);
    confirm.mockRestore();
  });

  it("does not ask when nothing is unsaved", async () => {
    offerUpdate();
    useEditor.setState({ tabs: [{ ...dirtyTab, text: "saved" }], activePath: "a.ts" });
    const confirm = vi.spyOn(window, "confirm");
    await useUpdater.getState().check();
    await useUpdater.getState().install();
    expect(confirm).not.toHaveBeenCalled();
    expect(relaunch).toHaveBeenCalledTimes(1);
    confirm.mockRestore();
  });
});
