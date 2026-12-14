import { describe, expect, it } from "vitest";
import { fsErrorMessage } from "./api";

describe("fsErrorMessage", () => {
  it("passes plain string errors from search commands through", () => {
    expect(fsErrorMessage("Invalid regular expression: unclosed group")).toBe("Invalid regular expression: unclosed group");
  });
  it("describes file-system errors", () => {
    expect(fsErrorMessage({ kind: "notFound" })).toBe("File not found");
    expect(fsErrorMessage({ kind: "noProject" })).toBe("No folder is open");
  });
  it("falls back for anything else", () => {
    expect(fsErrorMessage(new Error("boom"))).toBe("boom");
    expect(fsErrorMessage(42)).toBe("Something went wrong");
  });
});
