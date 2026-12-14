import * as monaco from "monaco-editor";
import { describe, expect, it } from "vitest";
import { disposeModel } from "./models";

// Runs against the REAL monaco-editor module. @monaco-editor/react names each model with
// Uri.parse(path) and reuses an existing model on mount (ignoring `value`), so a model left
// behind after its tab closes can bring discarded edits back.
describe("disposeModel", () => {
  it("disposes the model created for a path so reopening starts from the store's text", () => {
    const uri = monaco.Uri.parse("src/a.ts");
    const model = monaco.editor.createModel("discarded edits", "plaintext", uri);
    disposeModel("src/a.ts");
    expect(model.isDisposed()).toBe(true);
    expect(monaco.editor.getModel(uri)).toBeNull();
  });

  it("does nothing for a path with no model", () => {
    expect(() => disposeModel("never/opened.ts")).not.toThrow();
  });

  it("only touches the requested path", () => {
    const keep = monaco.editor.createModel("keep", "plaintext", monaco.Uri.parse("keep.ts"));
    monaco.editor.createModel("drop", "plaintext", monaco.Uri.parse("drop.ts"));
    disposeModel("drop.ts");
    expect(keep.isDisposed()).toBe(false);
    keep.dispose();
  });
});
