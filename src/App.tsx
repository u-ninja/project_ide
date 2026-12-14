import { useEffect } from "react";
import { AppShell } from "./components/layout/AppShell";
import { AssistantPanel } from "./features/assistant/AssistantPanel";
import { EditorArea } from "./features/editor/EditorArea";
import { useCloseGuard } from "./features/editor/useCloseGuard";
import { useEditor } from "./features/editor/editorStore";
import { Explorer } from "./features/explorer/Explorer";
import { SearchPanel } from "./features/search/SearchPanel";
import { useSidebar } from "./stores/sidebar";
import { UpdateDialog } from "./features/updater/UpdateDialog";
import { useUpdater } from "./features/updater/useUpdater";

function App() {
  useCloseGuard();
  const view = useSidebar((s) => s.view);

  // Look for an update once at launch. Silent unless one is found. Skipped in `tauri dev`,
  // where there is no signed build to compare against.
  useEffect(() => {
    if (import.meta.env.PROD) void useUpdater.getState().check();
  }, []);

  return (
    <>
      <AppShell
        sidebarLabel={view === "search" ? "Search" : "Explorer"}
        explorer={view === "search" ? <SearchPanel /> : <Explorer onOpenFile={(rel) => void useEditor.getState().openFile(rel)} />}
        editor={<EditorArea />}
        assistant={<AssistantPanel />}
      />
      <UpdateDialog />
    </>
  );
}

export default App;
