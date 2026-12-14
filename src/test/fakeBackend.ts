import { vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import type { DirEntry } from "../types/fs";

// Test double for the Rust commands. Pass a tree keyed by folder rel-path ("" = root).
export function fakeBackend(tree: Record<string, DirEntry[]>, projectName = "proj") {
  const calls: { cmd: string; args: Record<string, unknown> }[] = [];
  vi.mocked(invoke).mockImplementation((async (cmd: string, args: Record<string, unknown> = {}) => {
    calls.push({ cmd, args });
    if (cmd === "open_project") return { name: projectName, root: args.path };
    if (cmd === "list_dir") {
      const entries = tree[args.rel as string];
      if (!entries) throw { kind: "notFound" };
      return entries;
    }
    throw new Error(`unexpected command ${cmd}`);
  }) as unknown as typeof invoke);
  return calls;
}

export const dir = (name: string, rel = name): DirEntry => ({ name, relPath: rel, isDir: true });
export const file = (name: string, rel = name): DirEntry => ({ name, relPath: rel, isDir: false });
