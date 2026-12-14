import { check } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { initialUpdaterState, useUpdater } from "./useUpdater";

vi.mock("@tauri-apps/plugin-updater", () => ({ check: vi.fn() }));
vi.mock("@tauri-apps/plugin-process", () => ({ relaunch: vi.fn() }));

type Ev = { event: "Started"; data: { contentLength?: number } } | { event: "Progress"; data: { chunkLength: number } } | { event: "Finished" };

function fakeUpdate(events: Ev[] = [], opts: { failInstall?: boolean } = {}) {
  const downloadAndInstall = vi.fn(async (cb: (e: Ev) => void) => {
    for (const e of events) cb(e);
    if (opts.failInstall) throw new Error("bad signature");
  });
  vi.mocked(check).mockResolvedValue({ version: "0.2.0", body: "- Faster start", downloadAndInstall } as never);
  return downloadAndInstall;
}

const u = () => useUpdater.getState();

beforeEach(() => {
  vi.clearAllMocks();
  useUpdater.getState().dismiss(); // also forgets the plugin's pending update handle
  useUpdater.setState({ ...initialUpdaterState });
});

describe("useUpdater: checking", () => {
  it("a launch check with no update stays idle", async () => {
    vi.mocked(check).mockResolvedValue(null);
    await u().check();
    expect(u().status).toBe("idle");
  });

  it("a manual check with no update says up to date", async () => {
    vi.mocked(check).mockResolvedValue(null);
    await u().check(true);
    expect(u().status).toBe("uptodate");
  });

  it("an available update exposes its version and notes", async () => {
    fakeUpdate();
    await u().check();
    expect(u().status).toBe("available");
    expect(u().update).toEqual({ version: "0.2.0", notes: "- Faster start" });
  });

  it("an update without notes still works", async () => {
    vi.mocked(check).mockResolvedValue({ version: "0.2.0", body: undefined, downloadAndInstall: vi.fn() } as never);
    await u().check();
    expect(u().update?.notes).toBe("");
  });

  it("an offline launch check is silent", async () => {
    vi.mocked(check).mockRejectedValue(new Error("network"));
    await u().check();
    expect(u()).toMatchObject({ status: "idle", error: null });
  });

  it("an offline manual check shows a plain message", async () => {
    vi.mocked(check).mockRejectedValue(new Error("network"));
    await u().check(true);
    expect(u()).toMatchObject({ status: "error", error: "Couldn't check for updates" });
  });
});

describe("useUpdater: installing", () => {
  it("reports progress, then relaunches", async () => {
    const seen: number[] = [];
    useUpdater.subscribe((s) => seen.push(s.progress));
    fakeUpdate([
      { event: "Started", data: { contentLength: 100 } },
      { event: "Progress", data: { chunkLength: 40 } },
      { event: "Progress", data: { chunkLength: 60 } },
      { event: "Finished" },
    ]);
    await u().check();
    await u().install();
    expect(seen).toEqual(expect.arrayContaining([0.4, 1]));
    expect(relaunch).toHaveBeenCalledTimes(1);
  });

  it("copes with an unknown download size", async () => {
    fakeUpdate([{ event: "Started", data: {} }, { event: "Progress", data: { chunkLength: 10 } }, { event: "Finished" }]);
    await u().check();
    await u().install();
    expect(relaunch).toHaveBeenCalledTimes(1);
  });

  it("a failed install reports an error and does not relaunch", async () => {
    fakeUpdate([{ event: "Started", data: { contentLength: 10 } }], { failInstall: true });
    await u().check();
    await u().install();
    expect(u()).toMatchObject({ status: "error", error: "The update could not be installed" });
    expect(relaunch).not.toHaveBeenCalled();
  });

  it("install without a pending update does nothing", async () => {
    await u().install();
    expect(relaunch).not.toHaveBeenCalled();
    expect(u().status).toBe("idle");
  });

  it("Later dismisses without installing", async () => {
    const install = fakeUpdate();
    await u().check();
    u().dismiss();
    expect(u()).toMatchObject({ status: "idle", update: null });
    expect(install).not.toHaveBeenCalled();
  });
});
