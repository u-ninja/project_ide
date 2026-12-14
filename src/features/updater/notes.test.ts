import { describe, expect, it } from "vitest";
import { parseNotes } from "./notes";

describe("parseNotes", () => {
  it("turns bullets, headings and paragraphs into blocks", () => {
    const md = "## Added\n- Explorer icons\n* Indent guides\n\nA short paragraph.\n### Fixed\n- Crash on open";
    expect(parseNotes(md)).toEqual([
      { kind: "heading", text: "Added" },
      { kind: "item", text: "Explorer icons" },
      { kind: "item", text: "Indent guides" },
      { kind: "paragraph", text: "A short paragraph." },
      { kind: "heading", text: "Fixed" },
      { kind: "item", text: "Crash on open" },
    ]);
  });

  it("returns nothing for empty notes", () => {
    expect(parseNotes("")).toEqual([]);
    expect(parseNotes("  \n\n ")).toEqual([]);
  });

  it("keeps markup as plain text instead of interpreting it", () => {
    expect(parseNotes("- <img src=x onerror=alert(1)> **bold**")).toEqual([
      { kind: "item", text: "<img src=x onerror=alert(1)> **bold**" },
    ]);
  });

  it("handles Windows line endings", () => {
    expect(parseNotes("- one\r\n- two")).toHaveLength(2);
  });
});
