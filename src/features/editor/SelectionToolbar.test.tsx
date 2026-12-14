import { act, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";
import { initialSelectionState, useSelection } from "../../stores/selection";
import { SelectionToolbar } from "./SelectionToolbar";

const pick = () =>
  useSelection.getState().set({
    path: "a.ts",
    startLine: 3,
    endLine: 5,
    text: "return x;",
    anchor: { top: 120, left: 60, height: 20 },
  });

beforeEach(() => useSelection.setState({ ...initialSelectionState }));

describe("SelectionToolbar", () => {
  it("is hidden without a selection and visible with one", () => {
    render(<SelectionToolbar />);
    expect(screen.queryByRole("toolbar")).toBeNull();
    act(() => pick()); // the component is subscribed to the store and updates itself
    expect(screen.getByRole("toolbar", { name: "Selection actions" })).toBeInTheDocument();
    act(() => useSelection.getState().set(null));
    expect(screen.queryByRole("toolbar")).toBeNull();
  });

  it("is hidden for a whitespace-only selection", () => {
    useSelection.getState().set({ path: "a.ts", startLine: 1, endLine: 1, text: "   ", anchor: { top: 0, left: 0, height: 20 } });
    render(<SelectionToolbar />);
    expect(screen.queryByRole("toolbar")).toBeNull();
  });

  it("Explain sets mode explain and pins the selection", async () => {
    pick();
    render(<SelectionToolbar />);
    await userEvent.click(screen.getByRole("button", { name: "Explain" }));
    expect(useSelection.getState().mode).toBe("explain");
    expect(useSelection.getState().target).toMatchObject({ startLine: 3, endLine: 5 });
  });

  it("Edit and Ask buttons set their modes", async () => {
    pick();
    render(<SelectionToolbar />);
    await userEvent.click(screen.getByRole("button", { name: /^Edit/ }));
    expect(useSelection.getState().mode).toBe("edit");
    await userEvent.click(screen.getByRole("button", { name: /^Ask/ }));
    expect(useSelection.getState().mode).toBe("ask");
  });

  it("Cmd+K sets mode edit and Cmd+L sets mode ask from the keyboard", async () => {
    pick();
    render(<SelectionToolbar />);
    await userEvent.keyboard("{Meta>}k{/Meta}");
    expect(useSelection.getState().mode).toBe("edit");
    await userEvent.keyboard("{Meta>}l{/Meta}");
    expect(useSelection.getState().mode).toBe("ask");
  });

  it("Cmd+K does nothing without a selection", async () => {
    render(<SelectionToolbar />);
    await userEvent.keyboard("{Meta>}k{/Meta}");
    expect(useSelection.getState().mode).toBeNull();
  });
});
