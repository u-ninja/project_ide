import { beforeEach, describe, expect, it } from "vitest";
import { useSidebar } from "./sidebar";

beforeEach(() => useSidebar.setState({ view: "explorer" }));

describe("sidebar store", () => {
  it("starts on the explorer and switches views", () => {
    expect(useSidebar.getState().view).toBe("explorer");
    useSidebar.getState().setView("search");
    expect(useSidebar.getState().view).toBe("search");
  });
});
