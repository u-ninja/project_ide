import { describe, expect, it } from "vitest";
import { languageForPath } from "./language";

describe("languageForPath", () => {
  it.each([
    ["src/App.tsx", "typescript"],
    ["a.ts", "typescript"],
    ["a.js", "javascript"],
    ["a.jsx", "javascript"],
    ["package.json", "json"],
    ["README.md", "markdown"],
    ["src/lib.rs", "rust"],
    ["styles.css", "css"],
    ["index.html", "html"],
    ["Cargo.toml", "ini"],
    ["ci.yml", "yaml"],
    ["ci.yaml", "yaml"],
    ["Makefile", "plaintext"],
    ["notes.xyz", "plaintext"],
    ["UPPER.TS", "typescript"],
  ])("%s -> %s", (path, language) => {
    expect(languageForPath(path)).toBe(language);
  });
});
