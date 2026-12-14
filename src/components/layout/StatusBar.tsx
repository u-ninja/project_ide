export function StatusBar() {
  return (
    <footer className="flex h-6 flex-none items-center gap-4 border-t border-line bg-panel px-3 text-micro text-muted">
      <span>⎇ main</span>
      <span>UTF-8</span>
      <div className="flex-1" />
      <span className="flex items-center gap-1.5">
        <span className="h-[7px] w-[7px] rounded-full bg-faint" />
        AI not connected
      </span>
    </footer>
  );
}
