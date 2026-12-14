import { describe, expect, it } from "vitest";
import { extractNotes } from "./release-notes.mjs";

const CHANGELOG = `# Changelog

## [Unreleased]
- Not shipped yet

## [0.2.0] - 2026-12-20
### Added
- Faster start

### Fixed
- Crash on open

## [0.1.0] - 2026-12-14
- First release
`;

describe("extractNotes", () => {
  it("returns the section for a version, without its heading", () => {
    expect(extractNotes(CHANGELOG, "0.2.0")).toBe("### Added\n- Faster start\n\n### Fixed\n- Crash on open");
  });

  it("accepts a tag with a leading v", () => {
    expect(extractNotes(CHANGELOG, "v0.1.0")).toBe("- First release");
  });

  it("never returns the Unreleased section", () => {
    expect(() => extractNotes(CHANGELOG, "Unreleased")).toThrow(/no changelog entry/i);
  });

  it("throws a clear error when the version has no entry", () => {
    expect(() => extractNotes(CHANGELOG, "9.9.9")).toThrow(/no changelog entry for 9\.9\.9/i);
  });

  it("throws when the entry is empty", () => {
    expect(() => extractNotes("## [1.0.0] - 2026-01-01\n\n## [0.9.0]\n- x", "1.0.0")).toThrow(/empty/i);
  });

  it("does not confuse 0.1.0 with 0.1.01 or 10.1.0", () => {
    const md = "## [10.1.0]\n- ten\n\n## [0.1.0]\n- one";
    expect(extractNotes(md, "0.1.0")).toBe("- one");
  });
});
