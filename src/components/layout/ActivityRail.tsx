import type { ReactNode } from "react";
import { ArchitectureIcon, ExtensionsIcon, FilesIcon, GitIcon, SearchIcon } from "../ui/icons";

const ITEMS: { label: string; icon: ReactNode; active?: boolean }[] = [
  { label: "Explorer", icon: <FilesIcon />, active: true },
  { label: "Search", icon: <SearchIcon /> },
  { label: "Architecture", icon: <ArchitectureIcon /> },
  { label: "Source control", icon: <GitIcon /> },
  { label: "Extensions", icon: <ExtensionsIcon /> },
];

export function ActivityRail() {
  return (
    <nav aria-label="Activity" className="flex w-11 flex-none flex-col items-center gap-0.5 border-r border-line bg-surface pt-1.5">
      {ITEMS.map((item) => (
        <button
          key={item.label}
          type="button"
          aria-label={item.label}
          aria-current={item.active ? "page" : undefined}
          className={
            "flex h-9 w-9 items-center justify-center border-0 bg-transparent hover:bg-hover " +
            (item.active ? "border-l-2 border-accent text-strong" : "text-muted hover:text-strong")
          }
        >
          {item.icon}
        </button>
      ))}
    </nav>
  );
}
