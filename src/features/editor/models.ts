import * as monaco from "monaco-editor";

/**
 * Disposes the Monaco model for a closed tab. @monaco-editor/react names each model with
 * `Uri.parse(path)` and, when a model with that name already exists, reuses it and ignores the
 * `value` prop. Without this, text from a discarded tab comes back when the file is reopened,
 * while the store believes the tab is clean, and the next save would write it to disk.
 */
export function disposeModel(path: string): void {
  monaco.editor.getModel(monaco.Uri.parse(path))?.dispose();
}
