// Pulls one version's section out of CHANGELOG.md for the GitHub release body (and so for the
// in-app "What's new" dialog). Usage: node scripts/release-notes.mjs v0.2.0 [CHANGELOG.md]
import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";

export function extractNotes(changelog, version) {
  const wanted = version.replace(/^v/, "");
  if (wanted.toLowerCase() === "unreleased") throw new Error(`No changelog entry for ${wanted}`);

  const lines = changelog.split(/\r?\n/);
  const headingOf = (line) => /^##\s+\[([^\]]+)\]/.exec(line)?.[1];
  const start = lines.findIndex((line) => headingOf(line) === wanted);
  if (start < 0) throw new Error(`No changelog entry for ${wanted}`);

  let end = lines.findIndex((line, i) => i > start && headingOf(line) !== undefined);
  if (end < 0) end = lines.length;
  const body = lines.slice(start + 1, end).join("\n").trim();
  if (!body) throw new Error(`The changelog entry for ${wanted} is empty`);
  return body;
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [version, file = "CHANGELOG.md"] = process.argv.slice(2);
  if (!version) {
    console.error("usage: node scripts/release-notes.mjs <version> [CHANGELOG.md]");
    process.exit(2);
  }
  try {
    console.log(extractNotes(readFileSync(file, "utf8"), version));
  } catch (e) {
    console.error(e.message);
    process.exit(1);
  }
}
