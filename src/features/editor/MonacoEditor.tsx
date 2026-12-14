import Editor, { type BeforeMount, type OnMount } from "@monaco-editor/react";
import { useRef } from "react";
import "./monacoWorkers"; // side effect: local Monaco + workers, no CDN
import { NINJA_THEME, ninjaTheme } from "./monacoTheme";

interface Props {
  path: string;
  language: string;
  value: string;
  onChange: (text: string) => void;
  onSave: () => void;
}

export function MonacoEditor({ path, language, value, onChange, onSave }: Props) {
  // Monaco registers its command once at mount; the ref lets it call the latest onSave.
  const saveRef = useRef(onSave);
  saveRef.current = onSave;

  const beforeMount: BeforeMount = (monaco) => {
    monaco.editor.defineTheme(NINJA_THEME, ninjaTheme);
    // Monaco's built-in TypeScript checker knows nothing about the project's tsconfig, path
    // aliases or node_modules, so it flags valid imports. Keep syntax errors, drop semantic
    // ones until real diagnostics (a language server) arrive in a later phase.
    const quiet = { noSemanticValidation: true, noSyntaxValidation: false };
    monaco.languages.typescript.typescriptDefaults.setDiagnosticsOptions(quiet);
    monaco.languages.typescript.javascriptDefaults.setDiagnosticsOptions(quiet);
  };
  const onMount: OnMount = (editor, monaco) => {
    editor.addCommand(monaco.KeyMod.CtrlCmd | monaco.KeyCode.KeyS, () => saveRef.current());
  };

  return (
    <Editor
      // `path` gives each file its own model, so undo history survives switching tabs.
      path={path}
      language={language}
      value={value}
      theme={NINJA_THEME}
      beforeMount={beforeMount}
      onMount={onMount}
      onChange={(v) => onChange(v ?? "")}
      options={{
        fontFamily: "'JetBrains Mono Variable', ui-monospace, monospace",
        fontSize: 13,
        lineHeight: 20,
        minimap: { enabled: false },
        scrollBeyondLastLine: false,
        automaticLayout: true,
        padding: { top: 8 },
        renderLineHighlight: "line",
        smoothScrolling: true,
        fixedOverflowWidgets: true,
      }}
    />
  );
}
