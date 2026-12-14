import { AppShell } from "./components/layout/AppShell";
import { AssistantPanel } from "./features/assistant/AssistantPanel";
import { EditorArea } from "./features/editor/EditorArea";
import { useEditor } from "./features/editor/editorStore";
import { Explorer } from "./features/explorer/Explorer";

function App() {
  return (
    <AppShell
      explorer={<Explorer onOpenFile={(rel) => void useEditor.getState().openFile(rel)} />}
      editor={<EditorArea />}
      assistant={<AssistantPanel />}
    />
  );
}

export default App;
