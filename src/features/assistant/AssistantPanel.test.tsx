import { render, screen, act } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import { initialSelectionState, useSelection } from "../../stores/selection";
import { AssistantPanel } from "./AssistantPanel";

const pick = () =>
  useSelection.getState().set({ path: "a.ts", startLine: 1, endLine: 2, text: "let a;", anchor: { top: 0, left: 0, height: 20 } });

beforeEach(() => useSelection.setState({ ...initialSelectionState }));

describe("AssistantPanel", () => {
  it("shows the four tabs with Chat first", () => {
    render(<AssistantPanel />);
    expect(screen.getAllByRole("tab").map((t) => t.textContent)).toEqual(["Chat", "Explain", "Plan", "Activity"]);
    expect(screen.getByRole("tab", { name: "Chat" })).toHaveAttribute("aria-selected", "true");
  });

  it("opens the Explain tab with the pinned selection when Explain is chosen", () => {
    render(<AssistantPanel />);
    act(() => {
      pick();
      useSelection.getState().setMode("explain");
    });
    expect(screen.getByRole("tab", { name: "Explain" })).toHaveAttribute("aria-selected", "true");
    expect(screen.getByText("let a;")).toBeInTheDocument();
  });

  it("Ask returns to the Chat tab", async () => {
    render(<AssistantPanel />);
    act(() => {
      pick();
      useSelection.getState().setMode("explain");
    });
    act(() => useSelection.getState().setMode("ask"));
    expect(screen.getByRole("tab", { name: "Chat" })).toHaveAttribute("aria-selected", "true");
  });

  it("tabs can be switched by hand and Plan/Activity are honest placeholders", async () => {
    render(<AssistantPanel />);
    await userEvent.click(screen.getByRole("tab", { name: "Plan" }));
    expect(screen.getByRole("tabpanel")).toHaveTextContent(/later phase/i);
  });
});
