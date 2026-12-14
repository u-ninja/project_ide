import { describe, expect, it } from "vitest";

describe("test tooling", () => {
  it("runs Vitest with a DOM and jest-dom matchers", () => {
    const el = document.createElement("button");
    el.textContent = "ok";
    document.body.append(el);
    expect(el).toBeInTheDocument();
    expect(1 + 1).toBe(2);
  });
});
