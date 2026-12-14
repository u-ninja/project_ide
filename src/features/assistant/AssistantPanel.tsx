import { useEffect, useState } from "react";
import { useSelection } from "../../stores/selection";
import { ExplainView } from "./ExplainView";

const TABS = ["Chat", "Explain", "Plan", "Activity"] as const;
type Tab = (typeof TABS)[number];

const PLACEHOLDER: Record<Exclude<Tab, "Explain">, string> = {
  Chat: "Chat with the assistant arrives in a later phase.",
  Plan: "The implementation plan view arrives in a later phase.",
  Activity: "Agent activity arrives in a later phase.",
};

export function AssistantPanel() {
  const mode = useSelection((s) => s.mode);
  const target = useSelection((s) => s.target);
  const seq = useSelection((s) => s.seq);
  const [tab, setTab] = useState<Tab>("Chat");

  // Choosing Explain/Edit/Ask in the editor brings the matching tab forward, every time.
  useEffect(() => {
    if (!mode) return;
    setTab(mode === "ask" ? "Chat" : "Explain");
  }, [mode, seq]);

  return (
    <div className="flex h-full flex-col">
      <div role="tablist" aria-label="Assistant" className="flex h-[34px] flex-none items-center gap-4 border-b border-line px-3.5 text-ui-lg">
        {TABS.map((t) => (
          <button
            key={t}
            type="button"
            role="tab"
            aria-selected={tab === t}
            onClick={() => setTab(t)}
            className={
              "h-full border-0 border-b-2 bg-transparent " +
              (tab === t ? "border-accent text-strong" : "border-transparent text-muted hover:text-strong")
            }
          >
            {t}
          </button>
        ))}
      </div>
      <div role="tabpanel" aria-label={tab} className="min-h-0 flex-1 overflow-auto">
        {tab === "Explain" ? (
          <ExplainView mode={mode === "edit" ? "edit" : "explain"} target={target} />
        ) : (
          <p className="m-0 p-6 text-center text-ui text-muted">{PLACEHOLDER[tab]}</p>
        )}
      </div>
      <div className="flex-none border-t border-line p-3.5">
        <div
          aria-disabled="true"
          className="flex h-9 items-center rounded-card border border-line-strong bg-canvas px-3 text-ui-lg text-muted"
        >
          {target ? "Ask about this selection…" : "Ask anything about your code…"}
        </div>
      </div>
    </div>
  );
}
