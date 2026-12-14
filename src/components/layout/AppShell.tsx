import type { ReactNode } from "react";
import { Group, Panel, Separator } from "react-resizable-panels";
import { useLayout, LAYOUT_LIMITS } from "../../stores/layout";
import { ActivityRail } from "./ActivityRail";
import { BottomPanel } from "./BottomPanel";
import { StatusBar } from "./StatusBar";
import { Toolbar } from "./Toolbar";

type Props = { explorer: ReactNode; editor: ReactNode; assistant: ReactNode; sidebarLabel?: string };

const vSep = "w-px flex-none bg-line hover:bg-accent focus-visible:bg-accent";
const hSep = "h-px flex-none bg-line hover:bg-accent focus-visible:bg-accent";

export function AppShell({ explorer, editor, assistant, sidebarLabel = "Explorer" }: Props) {
  const { sidebarWidth, assistantWidth, bottomHeight, setSize } = useLayout();
  const L = LAYOUT_LIMITS;

  return (
    <div className="flex h-full min-w-[1100px] flex-col bg-canvas">
      <Toolbar />
      <div className="flex min-h-0 flex-1">
        <ActivityRail />
        {/* Numbers are pixels in react-resizable-panels v4; onResize reports the new pixel size. */}
        <Group orientation="horizontal" className="min-w-0 flex-1">
          <Panel
            id="explorer"
            defaultSize={sidebarWidth}
            minSize={L.sidebarWidth.min}
            maxSize={L.sidebarWidth.max}
            groupResizeBehavior="preserve-pixel-size"
            onResize={(s) => setSize("sidebarWidth", s.inPixels)}
          >
            <aside aria-label={sidebarLabel} className="h-full overflow-hidden bg-surface">
              {explorer}
            </aside>
          </Panel>
          <Separator className={vSep} />
          <Panel id="center" minSize={320}>
            <Group orientation="vertical">
              <Panel id="editor" minSize={160}>
                <main className="h-full min-w-0 overflow-hidden bg-surface">{editor}</main>
              </Panel>
              <Separator className={hSep} />
              <Panel
                id="bottom"
                defaultSize={bottomHeight}
                minSize={L.bottomHeight.min}
                maxSize={L.bottomHeight.max}
                groupResizeBehavior="preserve-pixel-size"
                onResize={(s) => setSize("bottomHeight", s.inPixels)}
              >
                <BottomPanel />
              </Panel>
            </Group>
          </Panel>
          <Separator className={vSep} />
          <Panel
            id="assistant"
            defaultSize={assistantWidth}
            minSize={L.assistantWidth.min}
            maxSize={L.assistantWidth.max}
            groupResizeBehavior="preserve-pixel-size"
            onResize={(s) => setSize("assistantWidth", s.inPixels)}
          >
            <aside aria-label="AI assistant" className="h-full overflow-hidden bg-panel">
              {assistant}
            </aside>
          </Panel>
        </Group>
      </div>
      <StatusBar />
    </div>
  );
}
