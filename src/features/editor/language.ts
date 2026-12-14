// File extension -> Monaco language id. Anything unknown is plain text.
const BY_EXTENSION: Record<string, string> = {
  ts: "typescript", tsx: "typescript", mts: "typescript", cts: "typescript",
  js: "javascript", jsx: "javascript", mjs: "javascript", cjs: "javascript",
  json: "json", jsonc: "json",
  md: "markdown", mdx: "markdown",
  rs: "rust",
  css: "css", scss: "scss", less: "less",
  html: "html", htm: "html",
  toml: "ini", ini: "ini", // Monaco has no TOML grammar; INI highlights it acceptably
  yaml: "yaml", yml: "yaml",
  sh: "shell", py: "python", go: "go", sql: "sql", xml: "xml", svg: "xml",
};

export function languageForPath(path: string): string {
  const name = path.split("/").pop() ?? path;
  const dot = name.lastIndexOf(".");
  if (dot <= 0) return "plaintext";
  return BY_EXTENSION[name.slice(dot + 1).toLowerCase()] ?? "plaintext";
}
