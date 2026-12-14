// Mirrors the Rust structs in src-tauri/src/fs (serde camelCase).
export interface ProjectInfo {
  name: string;
  root: string;
}

export interface DirEntry {
  name: string;
  relPath: string;
  isDir: boolean;
}

export interface FileContent {
  text: string;
  mtimeMs: number;
}

// Mirrors `FsError` in error.rs: {"kind": "...", "detail": ...}
export type FsError =
  | { kind: "noProject" }
  | { kind: "outsideProject" }
  | { kind: "notFound" }
  | { kind: "notText" }
  | { kind: "tooLarge"; detail: { bytes: number } }
  | { kind: "stale"; detail: { currentMtimeMs: number } }
  | { kind: "io"; detail: string };
