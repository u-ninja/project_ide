import { vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";

interface DiskFile {
  text: string;
  mtime: number;
}

// In-memory stand-in for the Rust read_file / write_file commands, with the same rules:
// refuses binary and huge files, and refuses a write whose expected mtime is out of date.
export function fakeDisk(files: Record<string, string>) {
  const disk = new Map<string, DiskFile>(Object.entries(files).map(([p, text]) => [p, { text, mtime: 1000 }]));
  const calls: { cmd: string; args: Record<string, unknown> }[] = [];

  vi.mocked(invoke).mockImplementation((async (cmd: string, args: Record<string, unknown> = {}) => {
    calls.push({ cmd, args });
    const rel = args.rel as string;
    if (cmd === "read_file") {
      if (rel.endsWith(".bin")) throw { kind: "notText" };
      if (rel.startsWith("big")) throw { kind: "tooLarge", detail: { bytes: 6 * 1024 * 1024 } };
      const f = disk.get(rel);
      if (!f) throw { kind: "notFound" };
      return { text: f.text, mtimeMs: f.mtime };
    }
    if (cmd === "write_file") {
      const expected = args.expectedMtimeMs as number | null;
      const f = disk.get(rel);
      if (expected !== null && !f) throw { kind: "notFound" };
      if (expected !== null && f && f.mtime !== expected) {
        throw { kind: "stale", detail: { currentMtimeMs: f.mtime } };
      }
      const mtime = (f?.mtime ?? 1000) + 1;
      disk.set(rel, { text: args.text as string, mtime });
      return mtime;
    }
    throw new Error(`unexpected command ${cmd}`);
  }) as unknown as typeof invoke);

  return {
    disk,
    calls,
    /** Another program edits the file. */
    externalEdit(rel: string, text: string) {
      disk.set(rel, { text, mtime: (disk.get(rel)?.mtime ?? 1000) + 10 });
    },
    /** Another program deletes the file. */
    externalDelete(rel: string) {
      disk.delete(rel);
    },
  };
}
