import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { UpdateDialog } from "./UpdateDialog";
import { initialUpdaterState, useUpdater } from "./useUpdater";

vi.mock("@tauri-apps/plugin-updater", () => ({ check: vi.fn() }));
vi.mock("@tauri-apps/plugin-process", () => ({ relaunch: vi.fn() }));

beforeEach(() => useUpdater.setState({ ...initialUpdaterState }));

const available = {
  status: "available" as const,
  update: { version: "0.2.0", notes: "## Added\n- Faster start\n- Dark mode fixes" },
};

describe("UpdateDialog", () => {
  it("renders nothing when idle", () => {
    render(<UpdateDialog />);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("shows the version and the notes as a list", () => {
    useUpdater.setState(available);
    render(<UpdateDialog />);
    expect(screen.getByRole("dialog", { name: /what's new/i })).toBeInTheDocument();
    expect(screen.getByText(/0\.2\.0/)).toBeInTheDocument();
    expect(screen.getAllByRole("listitem").map((li) => li.textContent)).toEqual(["Faster start", "Dark mode fixes"]);
  });

  it("says so when a release has no notes", () => {
    useUpdater.setState({ status: "available", update: { version: "0.2.0", notes: "" } });
    render(<UpdateDialog />);
    expect(screen.getByText(/no release notes/i)).toBeInTheDocument();
  });

  it("Install and restart starts the install", async () => {
    const install = vi.fn(async () => {});
    useUpdater.setState({ ...available, install });
    render(<UpdateDialog />);
    await userEvent.click(screen.getByRole("button", { name: "Install and restart" }));
    expect(install).toHaveBeenCalledTimes(1);
  });

  it("Later dismisses without installing", async () => {
    const install = vi.fn(async () => {});
    useUpdater.setState({ ...available, install });
    render(<UpdateDialog />);
    await userEvent.click(screen.getByRole("button", { name: "Later" }));
    expect(install).not.toHaveBeenCalled();
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("shows download progress and disables the buttons while downloading", () => {
    useUpdater.setState({ ...available, status: "downloading", progress: 0.4 });
    render(<UpdateDialog />);
    expect(screen.getByRole("progressbar")).toHaveAttribute("aria-valuenow", "40");
    expect(screen.getByRole("button", { name: /install/i })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Later" })).toBeDisabled();
  });

  it("shows an up-to-date message after a manual check", () => {
    useUpdater.setState({ status: "uptodate" });
    render(<UpdateDialog />);
    expect(screen.getByRole("dialog")).toHaveTextContent(/latest version/i);
  });

  it("shows an error with a way to close it", async () => {
    useUpdater.setState({ status: "error", error: "Couldn't check for updates" });
    render(<UpdateDialog />);
    expect(screen.getByRole("alert")).toHaveTextContent("Couldn't check for updates");
    await userEvent.click(screen.getByRole("button", { name: "Close" }));
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});
