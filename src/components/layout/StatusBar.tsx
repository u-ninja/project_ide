import { useUpdater } from "../../features/updater/useUpdater";

export function StatusBar() {
  const check = useUpdater((s) => s.check);
  return (
    <footer className="flex h-6 flex-none items-center gap-4 border-t border-line bg-panel px-3 text-micro text-muted">
      <span>⎇ main</span>
      <span>UTF-8</span>
      <div className="flex-1" />
      <button
        type="button"
        onClick={() => void check(true)}
        className="h-5 rounded-ctl border-0 bg-transparent px-1.5 text-micro text-muted hover:bg-hover hover:text-strong"
      >
        Check for updates
      </button>
      <span className="flex items-center gap-1.5">
        <span className="h-[7px] w-[7px] rounded-full bg-faint" />
        AI not connected
      </span>
    </footer>
  );
}
