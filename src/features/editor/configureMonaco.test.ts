import * as monaco from "monaco-editor";
import { describe, expect, it } from "vitest";
import { configureMonaco } from "./configureMonaco";
import { NJCODE_THEME } from "./monacoTheme";

// Runs against the REAL monaco-editor module: a wrong namespace (it moved between versions)
// type-checks but throws at runtime and blanks the whole app, so pin it here.
describe("configureMonaco", () => {
  it("applies the theme and quiet TypeScript diagnostics without throwing", () => {
    expect(() => configureMonaco(monaco)).not.toThrow();
    const opts = monaco.typescript.typescriptDefaults.getDiagnosticsOptions();
    expect(opts.noSemanticValidation).toBe(true);
    expect(opts.noSyntaxValidation).toBe(false);
    expect(monaco.typescript.javascriptDefaults.getDiagnosticsOptions().noSemanticValidation).toBe(true);
  });

  it("registers the NJCode theme", () => {
    configureMonaco(monaco);
    expect(() => monaco.editor.setTheme(NJCODE_THEME)).not.toThrow();
  });
});
