import type { editor } from "monaco-editor";

// Colors from the approved mockup (see src/styles/tokens.css).
export const NJCODE_THEME = "njcode-dark";

export const njcodeTheme: editor.IStandaloneThemeData = {
  base: "vs-dark",
  inherit: true,
  rules: [
    { token: "keyword", foreground: "9aa5ff" },
    { token: "string", foreground: "9ccf9c" },
    { token: "comment", foreground: "6f757d", fontStyle: "italic" },
    { token: "type", foreground: "7fc4d4" },
    { token: "type.identifier", foreground: "7fc4d4" },
    { token: "number", foreground: "e6c78a" },
    { token: "identifier", foreground: "d4d7dc" },
  ],
  colors: {
    "editor.background": "#121417",
    "editor.foreground": "#d4d7dc",
    "editorLineNumber.foreground": "#6b7078",
    "editorLineNumber.activeForeground": "#aab4ff",
    "editor.lineHighlightBackground": "#16181b",
    "editor.selectionBackground": "#8b9bff40",
    "editor.inactiveSelectionBackground": "#8b9bff22",
    "editorCursor.foreground": "#8b9bff",
    "editorIndentGuide.background1": "#25282c",
    "editorIndentGuide.activeBackground1": "#343840",
    "editorWidget.background": "#1d2026",
    "editorWidget.border": "#343840",
    "scrollbarSlider.background": "#343840aa",
  },
};
