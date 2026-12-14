import { useRef, type KeyboardEvent } from "react";
import { useEditor } from "../editor/editorStore";
import { useSearch } from "./searchStore";

const chip = "h-6 min-w-6 rounded-ctl border px-1.5 text-micro";

function Highlighted({ text, start, len }: { text: string; start: number; len: number }) {
  if (len <= 0 || start < 0 || start >= text.length) return <>{text}</>;
  return (
    <>
      {text.slice(0, start)}
      <mark className="rounded-sm bg-accent/30 text-strong">{text.slice(start, start + len)}</mark>
      {text.slice(start + len)}
    </>
  );
}

export function SearchPanel() {
  const { query, mode, opts, text, symbols, searching, error, setQuery, setMode, toggleOption } = useSearch();
  const openFileAt = useEditor((s) => s.openFileAt);
  const input = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLDivElement>(null);

  const results = () => Array.from(list.current?.querySelectorAll<HTMLElement>("[data-result]") ?? []);
  function focusFrom(delta: number) {
    const all = results();
    const at = all.indexOf(document.activeElement as HTMLElement);
    const next = at + delta;
    if (next < 0) input.current?.focus();
    else all[Math.min(next, all.length - 1)]?.focus();
  }
  function onInputKey(e: KeyboardEvent) {
    if (e.key === "ArrowDown") {
      e.preventDefault();
      results()[0]?.focus();
    }
  }
  function onListKey(e: KeyboardEvent) {
    if (e.key === "ArrowDown") {
      e.preventDefault();
      focusFrom(1);
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      focusFrom(-1);
    }
  }

  const items = mode === "text" ? text?.items : symbols?.items;
  const truncated = (mode === "text" ? text?.truncated : symbols?.truncated) ?? false;
  const byFile = new Map<string, NonNullable<typeof text>["items"]>();
  if (mode === "text") for (const m of text?.items ?? []) byFile.set(m.relPath, [...(byFile.get(m.relPath) ?? []), m]);

  return (
    <div className="flex h-full flex-col">
      <div className="flex h-[30px] flex-none items-center px-3 text-micro uppercase tracking-[0.8px] text-muted">Search</div>
      <div className="flex flex-none flex-col gap-2 px-3 pb-2">
        <input
          ref={input}
          type="text"
          aria-label="Search"
          placeholder="Search in project"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          onKeyDown={onInputKey}
          className="h-7 rounded-ctl border border-line-strong bg-canvas px-2 text-ui-lg text-strong placeholder:text-muted"
        />
        <div className="flex items-center gap-1.5">
          <div role="tablist" aria-label="Search in" className="flex gap-1">
            {(["text", "symbols"] as const).map((m) => (
              <button
                key={m}
                type="button"
                role="tab"
                aria-selected={mode === m}
                onClick={() => setMode(m)}
                className={`${chip} ${mode === m ? "border-accent text-strong" : "border-line text-muted hover:text-strong"}`}
              >
                {m === "text" ? "Text" : "Symbols"}
              </button>
            ))}
          </div>
          <div className="flex-1" />
          {mode === "text" && (
            <>
              <button type="button" aria-label="Match case" aria-pressed={opts.caseSensitive} onClick={() => toggleOption("caseSensitive")} className={`${chip} font-mono ${opts.caseSensitive ? "border-accent text-strong" : "border-line text-muted"}`}>
                Aa
              </button>
              <button type="button" aria-label="Use regular expression" aria-pressed={opts.regex} onClick={() => toggleOption("regex")} className={`${chip} font-mono ${opts.regex ? "border-accent text-strong" : "border-line text-muted"}`}>
                .*
              </button>
            </>
          )}
        </div>
      </div>

      <div ref={list} onKeyDown={onListKey} className="min-h-0 flex-1 overflow-auto px-1.5 pb-2 text-ui">
        {error ? (
          <p role="alert" className="m-0 px-2 py-1 text-ui text-remove">
            {error}
          </p>
        ) : !query.trim() ? (
          <p className="m-0 px-2 py-1 text-muted">Type to search all files in the project.</p>
        ) : (
          <>
            <p className="m-0 px-2 py-1 text-muted">
              {searching
                ? "Searching…"
                : items && items.length > 0
                  ? mode === "text"
                    ? `${items.length} results in ${byFile.size} files`
                    : `${items.length} symbols`
                  : items
                    ? <>No results for “{query}”</>
                    : null}
            </p>
            {truncated && items && (
              <p className="m-0 px-2 pb-1 text-warn">Showing the first {items.length} results. Refine your search to narrow them.</p>
            )}
            {mode === "text" &&
              Array.from(byFile.entries()).map(([file, matches]) => (
                <section key={file} className="mb-1">
                  <h3 className="m-0 truncate px-2 py-1 text-ui font-medium text-text">{file}</h3>
                  {matches.map((m) => (
                    <button
                      key={`${m.line}:${m.column}`}
                      type="button"
                      data-result
                      onClick={() => void openFileAt(m.relPath, m.line)}
                      className="flex w-full items-baseline gap-2 rounded-[4px] border-0 bg-transparent px-2 py-[3px] text-left text-text hover:bg-hover"
                    >
                      <span className="w-8 flex-none text-right text-faint tabular-nums">{m.line}</span>
                      <span className="truncate font-mono text-[12px]">
                        <Highlighted text={m.preview} start={m.matchStart} len={m.matchLen} />
                      </span>
                    </button>
                  ))}
                </section>
              ))}
            {mode === "symbols" &&
              symbols?.items.map((h) => (
                <button
                  key={`${h.relPath}:${h.line}:${h.name}`}
                  type="button"
                  data-result
                  onClick={() => void openFileAt(h.relPath, h.line)}
                  className="flex w-full flex-col gap-0.5 rounded-[4px] border-0 bg-transparent px-2 py-1 text-left hover:bg-hover"
                >
                  <span className="flex items-baseline gap-2">
                    <span className="truncate font-mono text-[12px] text-strong">{h.name}</span>
                    <span className="flex-none text-micro text-muted">{h.kind}</span>
                  </span>
                  <span className="truncate text-micro text-faint">{`${h.relPath}:${h.line}`}</span>
                </button>
              ))}
          </>
        )}
      </div>
    </div>
  );
}
