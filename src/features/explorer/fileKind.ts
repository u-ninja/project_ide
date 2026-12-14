export type FileKind =
  | "folder"
  | "typescript"
  | "javascript"
  | "json"
  | "markdown"
  | "rust"
  | "css"
  | "html"
  | "config"
  | "git"
  | "image"
  | "lock"
  | "file";

const LOCK_NAMES = new Set(["pnpm-lock.yaml", "package-lock.json", "yarn.lock", "bun.lockb"]);
const GIT_NAMES = new Set([".gitignore", ".gitattributes", ".gitkeep", ".gitmodules"]);

const BY_EXTENSION: Record<string, FileKind> = {
  ts: "typescript", tsx: "typescript", mts: "typescript", cts: "typescript",
  js: "javascript", jsx: "javascript", mjs: "javascript", cjs: "javascript",
  json: "json", jsonc: "json",
  md: "markdown", mdx: "markdown",
  rs: "rust",
  css: "css", scss: "css", sass: "css", less: "css",
  html: "html", htm: "html",
  toml: "config", yaml: "config", yml: "config", ini: "config",
  png: "image", jpg: "image", jpeg: "image", gif: "image", svg: "image", webp: "image", ico: "image",
};

/** Picks the icon family for a directory entry from its name (no disk access). */
export function fileKind(name: string, isDir: boolean): FileKind {
  if (isDir) return "folder";
  if (LOCK_NAMES.has(name) || name.endsWith(".lock")) return "lock";
  if (GIT_NAMES.has(name)) return "git";
  if (name.startsWith(".env")) return "config";
  const dot = name.lastIndexOf(".");
  if (dot <= 0) return "file";
  return BY_EXTENSION[name.slice(dot + 1).toLowerCase()] ?? "file";
}
