import { DiffEditor, type BeforeMount } from "@monaco-editor/react";
import "./monacoWorkers"; // side effect: local Monaco + workers, no CDN
import { configureMonaco } from "./configureMonaco";
import { NJCODE_THEME } from "./monacoTheme";

interface Props {
  /** The file as it is on disk now. */
  original: string;
  /** The user's edits. */
  modified: string;
  language: string;
}

// Read-only, side by side: disk on the left, the user's text on the right. Looking changes nothing.
export function DiffViewer({ original, modified, language }: Props) {
  const beforeMount: BeforeMount = (monaco) => configureMonaco(monaco);
  return (
    <DiffEditor
      original={original}
      modified={modified}
      language={language}
      theme={NJCODE_THEME}
      beforeMount={beforeMount}
      options={{
        readOnly: true,
        originalEditable: false,
        renderSideBySide: true,
        fontFamily: "'JetBrains Mono Variable', ui-monospace, monospace",
        fontSize: 13,
        lineHeight: 20,
        minimap: { enabled: false },
        scrollBeyondLastLine: false,
        automaticLayout: true,
        padding: { top: 8 },
        fixedOverflowWidgets: true,
      }}
    />
  );
}
