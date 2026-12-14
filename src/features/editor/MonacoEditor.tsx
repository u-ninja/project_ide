import Editor, { type BeforeMount, type OnMount } from "@monaco-editor/react";
import type * as Monaco from "monaco-editor";
import { useEffect, useRef } from "react";
import type { Mode, SelectionInput } from "../../stores/selection";
import "./monacoWorkers"; // side effect: local Monaco + workers, no CDN
import { configureMonaco } from "./configureMonaco";
import { NJCODE_THEME } from "./monacoTheme";

interface Props {
  path: string;
  language: string;
  value: string;
  onChange: (text: string) => void;
  onSave: () => void;
  /** Called with the real selection (null when collapsed) as it changes. */
  onSelectionChange: (sel: SelectionInput | null) => void;
  /** Cmd/Ctrl+K and Cmd/Ctrl+L inside the editor. */
  onAction: (mode: Mode) => void;
  /** Lines to mark as "the code the assistant is working on". */
  highlight: { startLine: number; endLine: number } | null;
}

export function MonacoEditor({ path, language, value, onChange, onSave, onSelectionChange, onAction, highlight }: Props) {
  // Monaco registers its commands and listeners once at mount; refs let them call the
  // latest props.
  const saveRef = useRef(onSave);
  const selectionRef = useRef(onSelectionChange);
  const actionRef = useRef(onAction);
  const pathRef = useRef(path);
  const highlightRef = useRef(highlight);
  saveRef.current = onSave;
  selectionRef.current = onSelectionChange;
  actionRef.current = onAction;
  pathRef.current = path;
  highlightRef.current = highlight;

  const monacoRef = useRef<typeof Monaco | null>(null);
  const decorations = useRef<Monaco.editor.IEditorDecorationsCollection | null>(null);

  function applyHighlight() {
    const monaco = monacoRef.current;
    const h = highlightRef.current;
    if (!monaco || !decorations.current) return;
    decorations.current.set(
      h
        ? [
            {
              range: new monaco.Range(h.startLine, 1, h.endLine, 1),
              options: { isWholeLine: true, className: "njcode-selected-line", linesDecorationsClassName: "njcode-selected-gutter" },
            },
          ]
        : [],
    );
  }
  useEffect(applyHighlight, [highlight, path]);

  const beforeMount: BeforeMount = (monaco) => configureMonaco(monaco);

  const onMount: OnMount = (editor, monaco) => {
    monacoRef.current = monaco;
    decorations.current = editor.createDecorationsCollection([]);
    applyHighlight();

    editor.addCommand(monaco.KeyMod.CtrlCmd | monaco.KeyCode.KeyS, () => saveRef.current());
    // These override Monaco's own Cmd+K chord prefix (comment/fold chords), which we do not use.
    editor.addCommand(monaco.KeyMod.CtrlCmd | monaco.KeyCode.KeyK, () => actionRef.current("edit"));
    editor.addCommand(monaco.KeyMod.CtrlCmd | monaco.KeyCode.KeyL, () => actionRef.current("ask"));

    // Report the real selection: file, lines, text, and where it starts on screen.
    const report = () => {
      const sel = editor.getSelection();
      const model = editor.getModel();
      if (!sel || !model || sel.isEmpty()) {
        selectionRef.current(null);
        return;
      }
      // A selection ending at column 1 of the next line does not really include that line.
      const endLine =
        sel.endColumn === 1 && sel.endLineNumber > sel.startLineNumber ? sel.endLineNumber - 1 : sel.endLineNumber;
      const pos = editor.getScrolledVisiblePosition({ lineNumber: sel.startLineNumber, column: sel.startColumn });
      selectionRef.current({
        path: pathRef.current,
        startLine: sel.startLineNumber,
        endLine,
        text: model.getValueInRange(sel),
        anchor: { top: pos?.top ?? 0, left: pos?.left ?? 0, height: pos?.height ?? 20 },
      });
    };
    editor.onDidChangeCursorSelection(report);
    editor.onDidScrollChange(report);
  };

  return (
    <Editor
      // `path` gives each file its own model, so undo history survives switching tabs.
      path={path}
      language={language}
      value={value}
      theme={NJCODE_THEME}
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
