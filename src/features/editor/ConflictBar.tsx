interface Props {
  message: string;
  /** Present only for a refused save: offers the two safe ways out. */
  onOverwrite?: () => void;
  onReload?: () => void;
}

export function ConflictBar({ message, onOverwrite, onReload }: Props) {
  return (
    <div role="alert" className="flex flex-none items-center gap-3 border-b border-line bg-raised px-3.5 py-1.5 text-ui">
      <span className="text-warn">{message}</span>
      <span className="text-muted">{onOverwrite ? "Your edits are still here and nothing was saved." : ""}</span>
      <div className="flex-1" />
      {onReload && (
        <button type="button" onClick={onReload} className="h-6 rounded-ctl border border-line-strong bg-transparent px-2.5 text-text hover:bg-hover">
          Reload from disk
        </button>
      )}
      {onOverwrite && (
        <button type="button" onClick={onOverwrite} className="h-6 rounded-ctl border-0 bg-accent px-2.5 font-semibold text-accent-ink hover:brightness-110">
          Overwrite
        </button>
      )}
    </div>
  );
}
