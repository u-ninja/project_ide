import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect } from "react";
import { isDirty, useEditor } from "./editorStore";

// Closing the window (red button, Cmd+W) with unsaved edits asks first. The edits are read at
// the moment of closing, not when the guard was installed.
export function useCloseGuard() {
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let disposed = false;
    void getCurrentWindow()
      .onCloseRequested((event) => {
        const unsaved = useEditor.getState().tabs.filter(isDirty).length;
        if (unsaved > 0 && !window.confirm(`You have unsaved changes in ${unsaved} file(s). Close and discard them?`)) {
          event.preventDefault();
        }
      })
      .then((fn) => {
        if (disposed) fn();
        else unlisten = fn;
      });
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);
}
