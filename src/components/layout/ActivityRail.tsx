import type { ReactNode } from "react";
import { useSidebar, type SidebarView } from "../../stores/sidebar";
import { ArchitectureIcon, ExtensionsIcon, FilesIcon, GitIcon, SearchIcon } from "../ui/icons";

// `view` marks the buttons that switch the sidebar; the others arrive in later phases.
const ITEMS: { label: string; icon: ReactNode; view?: SidebarView }[] = [
  { label: "Explorer", icon: <FilesIcon />, view: "explorer" },
  { label: "Search", icon: <SearchIcon />, view: "search" },
  { label: "Architecture", icon: <ArchitectureIcon /> },
  { label: "Source control", icon: <GitIcon /> },
  { label: "Extensions", icon: <ExtensionsIcon /> },
];

export function ActivityRail() {
  const { view, setView } = useSidebar();
  return (
    <nav aria-label="Activity" className="flex w-11 flex-none flex-col items-center gap-0.5 border-r border-line bg-surface pt-1.5">
      {ITEMS.map((item) => {
        const active = item.view !== undefined && item.view === view;
        return (
          <button
            key={item.label}
            type="button"
            aria-label={item.label}
            aria-current={active ? "page" : undefined}
            onClick={() => item.view && setView(item.view)}
            className={
              "flex h-9 w-9 items-center justify-center border-0 bg-transparent hover:bg-hover " +
              (active ? "border-l-2 border-accent text-strong" : "text-muted hover:text-strong")
            }
          >
            {item.icon}
          </button>
        );
      })}
    </nav>
  );
}
