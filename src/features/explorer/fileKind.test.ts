import { describe, expect, it } from "vitest";
import { fileKind } from "./fileKind";

describe("fileKind", () => {
  it.each([
    ["App.tsx", "typescript"],
    ["main.mts", "typescript"],
    ["main.js", "javascript"],
    ["package.json", "json"],
    ["README.md", "markdown"],
    ["lib.rs", "rust"],
    ["styles.css", "css"],
    ["index.html", "html"],
    ["Cargo.toml", "config"],
    ["docker-compose.yml", "config"],
    [".env.local", "config"],
    [".gitignore", "git"],
    ["logo.png", "image"],
    ["icon.svg", "image"],
    ["pnpm-lock.yaml", "lock"],
    ["Cargo.lock", "lock"],
    ["package-lock.json", "lock"],
    ["notes.xyz", "file"],
    ["Makefile", "file"],
  ] as const)("%s is %s", (name, kind) => {
    expect(fileKind(name, false)).toBe(kind);
  });

  it("folders are folders whatever their name", () => {
    expect(fileKind("src", true)).toBe("folder");
    expect(fileKind("archive.zip", true)).toBe("folder");
  });
});
