import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { initialUpdaterState, useUpdater } from "../../features/updater/useUpdater";
import { StatusBar } from "./StatusBar";

vi.mock("@tauri-apps/plugin-updater", () => ({ check: vi.fn() }));
vi.mock("@tauri-apps/plugin-process", () => ({ relaunch: vi.fn() }));

beforeEach(() => useUpdater.setState({ ...initialUpdaterState }));

describe("StatusBar", () => {
  it("has a Check for updates button that runs a manual check", async () => {
    const check = vi.fn(async () => {});
    useUpdater.setState({ check });
    render(<StatusBar />);
    await userEvent.click(screen.getByRole("button", { name: "Check for updates" }));
    expect(check).toHaveBeenCalledWith(true);
  });
});
