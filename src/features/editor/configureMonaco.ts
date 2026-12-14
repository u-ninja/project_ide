import type * as Monaco from "monaco-editor";
import { NJCODE_THEME, njcodeTheme } from "./monacoTheme";

type MonacoApi = typeof Monaco;

export function configureMonaco(monaco: MonacoApi) {
  monaco.editor.defineTheme(NJCODE_THEME, njcodeTheme);
  // Monaco's built-in TypeScript checker knows nothing about the project's tsconfig, path
  // aliases or node_modules, so it flags valid imports. Keep syntax errors, drop semantic
  // ones until real diagnostics (a language server) arrive in a later phase.
  const quiet = { noSemanticValidation: true, noSyntaxValidation: false };
  // Monaco 0.58 moved these to the top-level `monaco.typescript`; the old
  // `monaco.languages.typescript` is an empty stub that throws when used.
  monaco.typescript.typescriptDefaults.setDiagnosticsOptions(quiet);
  monaco.typescript.javascriptDefaults.setDiagnosticsOptions(quiet);
}
