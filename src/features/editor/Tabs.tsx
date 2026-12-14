import { isDirty, type Tab } from "./editorStore";

interface Props {
  tabs: Tab[];
  activePath: string;
  onSelect: (path: string) => void;
  onClose: (path: string) => void;
}

export function Tabs({ tabs, activePath, onSelect, onClose }: Props) {
  return (
    <div role="tablist" aria-label="Open files" className="flex h-[34px] flex-none overflow-x-auto border-b border-line bg-panel">
      {tabs.map((tab) => {
        const name = tab.path.split("/").pop() ?? tab.path;
        const selected = tab.path === activePath;
        return (
          <div
            key={tab.path}
            className={
              "flex flex-none items-center border-t-2 text-ui-lg " +
              (selected ? "border-accent bg-surface text-strong" : "border-transparent text-muted hover:bg-hover")
            }
          >
            <button
              type="button"
              role="tab"
              aria-selected={selected}
              title={tab.path}
              onClick={() => onSelect(tab.path)}
              className="flex h-full items-center gap-2 border-0 bg-transparent pl-3.5 pr-1 text-inherit"
            >
              {name}
              {isDirty(tab) && (
                <span role="img" aria-label="Unsaved changes" className="h-1.5 w-1.5 rounded-full bg-warn" />
              )}
            </button>
            <button
              type="button"
              aria-label={`Close ${name}`}
              onClick={() => onClose(tab.path)}
              className="mr-1.5 h-5 w-5 rounded-ctl border-0 bg-transparent text-muted hover:bg-hover hover:text-strong"
            >
              ×
            </button>
          </div>
        );
      })}
    </div>
  );
}
