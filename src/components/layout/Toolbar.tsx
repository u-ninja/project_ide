const ctl =
  "h-[26px] rounded-ctl border border-line bg-transparent px-2.5 text-ui text-text hover:bg-hover";

// Static in Phase 1: project, branch, provider and mode selectors are wired in later phases.
export function Toolbar() {
  return (
    <header className="flex h-10 flex-none items-center gap-2 border-b border-line bg-panel px-3">
      <span className="mr-1.5 text-body font-semibold tracking-wide text-strong">Ninja Code</span>
      <button type="button" className={ctl}>
        No project ▾
      </button>
      <button type="button" className={ctl}>
        ⎇ main
      </button>
      <div className="flex-1" />
      <button type="button" className={ctl}>
        Claude Code ▾
      </button>
      <button type="button" className={ctl}>
        Function-by-function ▾
      </button>
      <button type="button" className="h-[26px] rounded-ctl border-0 bg-accent px-3 text-ui font-semibold text-accent-ink hover:brightness-110">
        ▶ Run
      </button>
      <button type="button" className={ctl}>
        Debug
      </button>
      <button type="button" aria-label="Settings" className="h-[26px] w-[26px] rounded-ctl border-0 bg-transparent text-body text-muted hover:bg-hover">
        ⚙
      </button>
    </header>
  );
}
