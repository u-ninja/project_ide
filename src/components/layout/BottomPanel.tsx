const TABS = ["Terminal", "Problems", "Output", "Tests", "AI logs"];

// Placeholder: the panels behind these tabs arrive in later phases.
export function BottomPanel() {
  return (
    <section aria-label="Panel" className="flex h-full flex-col bg-surface">
      <div role="tablist" className="flex h-[30px] flex-none items-center gap-[18px] px-3.5 text-ui text-muted">
        {TABS.map((t, i) => (
          <button
            key={t}
            type="button"
            role="tab"
            aria-selected={i === 0}
            className={
              "border-0 border-b-2 bg-transparent py-1 " +
              (i === 0 ? "border-accent text-strong" : "border-transparent hover:text-strong")
            }
          >
            {t}
          </button>
        ))}
      </div>
      <p className="m-0 px-3.5 py-2 font-mono text-ui text-faint">The terminal arrives in a later phase.</p>
    </section>
  );
}
