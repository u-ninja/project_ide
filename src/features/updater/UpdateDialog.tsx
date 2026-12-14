import { parseNotes } from "./notes";
import { useUpdater } from "./useUpdater";

const button = "h-7 rounded-ctl px-3 text-ui disabled:cursor-default disabled:opacity-50";

function Shell({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/50">
      <div
        role="dialog"
        aria-modal="true"
        aria-label={label}
        className="flex max-h-[80vh] w-[440px] flex-col gap-3 rounded-card border border-line-strong bg-panel p-4 shadow-[0_12px_40px_rgba(0,0,0,0.5)]"
      >
        {children}
      </div>
    </div>
  );
}

export function UpdateDialog() {
  const { status, update, progress, error, install, dismiss } = useUpdater();

  if (status === "idle" || status === "checking") return null;

  if (status === "uptodate") {
    return (
      <Shell label="Up to date">
        <p className="m-0 text-ui-lg text-strong">You're on the latest version.</p>
        <div className="flex justify-end">
          <button type="button" autoFocus onClick={dismiss} className={`${button} border-0 bg-accent font-semibold text-accent-ink`}>
            Close
          </button>
        </div>
      </Shell>
    );
  }

  if (status === "error") {
    return (
      <Shell label="Update problem">
        <p role="alert" className="m-0 text-ui-lg text-remove">
          {error}
        </p>
        <div className="flex justify-end">
          <button type="button" autoFocus onClick={dismiss} className={`${button} border border-line-strong bg-transparent text-text hover:bg-hover`}>
            Close
          </button>
        </div>
      </Shell>
    );
  }

  const downloading = status === "downloading";
  const blocks = parseNotes(update?.notes ?? "");

  return (
    <Shell label={`What's new in ${update?.version}`}>
      <h2 className="m-0 text-body font-semibold text-strong">What's new in {update?.version}</h2>
      <div className="min-h-0 overflow-auto text-ui-lg leading-5 text-text">
        {blocks.length === 0 ? (
          <p className="m-0 text-muted">No release notes were provided for this version.</p>
        ) : (
          <NotesList blocks={blocks} />
        )}
      </div>
      {downloading && (
        <div
          role="progressbar"
          aria-label="Download progress"
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={progress > 0 ? Math.round(progress * 100) : undefined}
          className="h-1 overflow-hidden rounded-full bg-line"
        >
          <div className="h-full bg-accent transition-[width]" style={{ width: `${Math.max(progress, 0.05) * 100}%` }} />
        </div>
      )}
      <div className="flex justify-end gap-2">
        <button type="button" disabled={downloading} onClick={dismiss} className={`${button} border border-line-strong bg-transparent text-text hover:bg-hover`}>
          Later
        </button>
        <button
          type="button"
          autoFocus
          disabled={downloading}
          onClick={() => void install()}
          className={`${button} border-0 bg-accent font-semibold text-accent-ink hover:brightness-110`}
        >
          {downloading ? "Installing…" : "Install and restart"}
        </button>
      </div>
    </Shell>
  );
}

// Groups consecutive bullets into one <ul>; headings and paragraphs stand alone.
function NotesList({ blocks }: { blocks: ReturnType<typeof parseNotes> }) {
  const out: React.ReactNode[] = [];
  let items: string[] = [];
  const flush = () => {
    if (items.length) {
      out.push(
        <ul key={`ul-${out.length}`} className="m-0 list-disc pl-5">
          {items.map((t, i) => (
            <li key={i}>{t}</li>
          ))}
        </ul>,
      );
      items = [];
    }
  };
  blocks.forEach((b, i) => {
    if (b.kind === "item") {
      items.push(b.text);
      return;
    }
    flush();
    out.push(
      b.kind === "heading" ? (
        <h3 key={i} className="m-0 mt-2 text-micro font-medium uppercase tracking-[0.8px] text-muted">
          {b.text}
        </h3>
      ) : (
        <p key={i} className="m-0">
          {b.text}
        </p>
      ),
    );
  });
  flush();
  return <>{out}</>;
}
