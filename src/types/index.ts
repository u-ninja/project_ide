// Mirrors the Rust types in src-tauri/src/code_index (serde camelCase).
export type SymbolKind = "function" | "class" | "method" | "interface" | "typeAlias" | "enum" | "variable" | "component";

export interface TextOptions {
  regex: boolean;
  caseSensitive: boolean;
}

/** One matching line. `column` is 1-based; `matchStart`/`matchLen` locate the match in `preview`. */
export interface TextMatch {
  relPath: string;
  line: number;
  column: number;
  preview: string;
  matchStart: number;
  matchLen: number;
}

export interface SymbolHit {
  name: string;
  kind: SymbolKind;
  relPath: string;
  line: number;
}

export interface SearchResults<T> {
  items: T[];
  truncated: boolean;
}
