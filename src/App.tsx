import { AppShell } from "./components/layout/AppShell";
import { Explorer } from "./features/explorer/Explorer";

// Placeholder slots: the editor (Task 6) and assistant (Task 7) replace these.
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
      explorer={<Explorer />}
      editor={<Empty title="No file open" hint="Files you open appear here as tabs." />}
      assistant={<Empty title="AI assistant" hint="Select code to explain or edit it." />}
    />
  );
}

export default App;
