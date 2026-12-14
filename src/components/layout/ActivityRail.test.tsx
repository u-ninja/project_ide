import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import { useSidebar } from "../../stores/sidebar";
import { ActivityRail } from "./ActivityRail";

beforeEach(() => useSidebar.setState({ view: "explorer" }));

describe("ActivityRail", () => {
  it("marks the current view and switches between Explorer and Search", async () => {
    render(<ActivityRail />);
    expect(screen.getByRole("button", { name: "Explorer" })).toHaveAttribute("aria-current", "page");
    expect(screen.getByRole("button", { name: "Search" })).not.toHaveAttribute("aria-current");
    await userEvent.click(screen.getByRole("button", { name: "Search" }));
    expect(useSidebar.getState().view).toBe("search");
    expect(screen.getByRole("button", { name: "Search" })).toHaveAttribute("aria-current", "page");
    await userEvent.click(screen.getByRole("button", { name: "Explorer" }));
    expect(useSidebar.getState().view).toBe("explorer");
  });

  it("buttons for later features do not change the sidebar", async () => {
    render(<ActivityRail />);
    await userEvent.click(screen.getByRole("button", { name: "Architecture" }));
    expect(useSidebar.getState().view).toBe("explorer");
  });
});
