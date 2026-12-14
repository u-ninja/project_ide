import { AppShell } from "./components/layout/AppShell";
import { EditorArea } from "./features/editor/EditorArea";
import { useEditor } from "./features/editor/editorStore";
import { Explorer } from "./features/explorer/Explorer";

// Placeholder slot: the assistant (Task 7) replaces this.
function Empty({ title, hint }: { title: string; hint: string }) {
  return (
    <div className="flex h-full flex-col items-center justify-center gap-1 p-6 text-center">
      <p className="m-0 text-ui-lg text-strong">{title}</p>
      <p className="m-0 text-ui text-muted">{hint}</p>
    </div>
  );
}

function App() {
  return (
    <AppShell
      explorer={<Explorer onOpenFile={(rel) => void useEditor.getState().openFile(rel)} />}
      editor={<EditorArea />}
      assistant={<Empty title="AI assistant" hint="Select code to explain or edit it." />}
    />
  );
}

export default App;
