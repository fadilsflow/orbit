import { ContextMenu } from "@base-ui/react/context-menu";
import { errorMessage } from "@orbit/client-runtime/ade";
import { TitleEditor } from "./title-editor.tsx";
import type { ConnectionState, TerminalTransport } from "@orbit/client-runtime/terminals";
import type { Layout, LocalSession, Preferences, ShortcutAction } from "@orbit/contracts/ade";
import type { SplitDirection, SplitLayoutNode } from "@orbit/contracts/domain";
import type { PaneDrop } from "@orbit/contracts/layout";
import { Minimize2, RotateCcw, SplitSquareHorizontal, X } from "lucide-react";
import { useState } from "react";
import type { CSSProperties, DragEvent } from "react";
import {
  IconButton,
  isLive,
  PresetIcon,
  presetName,
  sessionPreset,
  ContextActions,
  openKeyboardContext,
  SessionStatus,
  type ActionItem,
} from "./chrome.tsx";
import { ResizeHandle } from "./resize.tsx";
import { TerminalView, type ViewRequest, type TerminalViewAction } from "./terminal-view.tsx";

import { paneMime } from "./terminal-tabs.tsx";
type Shared = {
  active: string | null;
  maximized: string | null;
  sessions: ReadonlyArray<LocalSession>;
  connection: ConnectionState;
  transport: TerminalTransport;
  appearance: Preferences;
  paneFontSizes: Readonly<Partial<Record<string, number>>>;
  allowWebgl: boolean;
  theme: "dark" | "light";
  request: ViewRequest | null;
  keys: (action: ShortcutAction) => string;
  onRename: (session: LocalSession, title: string) => Promise<void>;
  onEqualize: () => void;
  onFocus: (id: string) => void;
  onSplit: (id: string, direction: SplitDirection) => void;
  onResize: (id: string, ratio: number) => void;
  onDrop: (from: string, to: string, zone: PaneDrop) => void;
  onMaximize: (id: string) => void;
  onClose: (id: string) => void;
  onRestart: (session: LocalSession) => void;
  onView: (session: LocalSession, action: TerminalViewAction) => void;
  onDetails: (session: LocalSession) => void;
  onError: (message: string) => void;
  onFile: (session: LocalSession, path: string) => void;
};

function dropZone(event: DragEvent<HTMLElement>): PaneDrop {
  const outer = event.currentTarget.getBoundingClientRect();
  const x = (event.clientX - outer.left) / outer.width;
  const y = (event.clientY - outer.top) / outer.height;
  const nearest = Math.min(x, 1 - x, y, 1 - y);
  if (nearest > 0.26) return "center";
  if (nearest === x) return "left";
  if (nearest === 1 - x) return "right";
  return nearest === y ? "top" : "bottom";
}

function Pane({ id, session, shared }: { id: string; session: LocalSession; shared: Shared }) {
  const [zone, setZone] = useState<PaneDrop | null>(null);
  const [editing, setEditing] = useState(false);
  const active = id === shared.active;
  const maximized = id === shared.maximized;
  const hidden = Boolean(shared.maximized && !maximized);
  const expandLabel = maximized ? "Restore pane" : "Expand pane";
  const menu: ActionItem[] = [
    { label: "Copy", run: () => shared.onView(session, "copySelection") },
    { label: "Paste", run: () => shared.onView(session, "paste"), disabled: !isLive(session) },
    { label: "Select all", run: () => shared.onView(session, "selectAll") },
    {
      label: "Find in terminal",
      shortcut: shared.keys("search"),
      run: () => shared.onView(session, "search"),
    },
    {
      label: "Split right",
      shortcut: shared.keys("splitRight"),
      run: () => shared.onSplit(id, "horizontal"),
    },
    {
      label: "Split down",
      shortcut: shared.keys("splitDown"),
      run: () => shared.onSplit(id, "vertical"),
    },
    { label: "Equalize pane sizes", run: shared.onEqualize },
    { label: expandLabel, shortcut: shared.keys("maximize"), run: () => shared.onMaximize(id) },
    { label: "Set title…", run: () => setEditing(true) },
    { label: "Clear scrollback", run: () => shared.onView(session, "clear") },
    { label: "Copy terminal buffer", run: () => shared.onView(session, "copy") },
    { label: "Session details", run: () => shared.onDetails(session) },
    ...(!isLive(session)
      ? [{ label: "Restart session", run: () => shared.onRestart(session) }]
      : []),
    { label: "Close pane", shortcut: shared.keys("closePane"), run: () => shared.onClose(id) },
  ];
  return (
    <ContextMenu.Root
      onOpenChange={(open) => {
        if (open) shared.onFocus(id);
      }}
    >
      <ContextMenu.Trigger
        render={<section />}
        className="terminal-pane"
        aria-label={session.title + " pane"}
        aria-hidden={hidden || undefined}
        data-active={active}
        data-maximized={maximized}
        data-hidden={hidden}
        data-pane-id={id}
        onPointerDown={(event) => {
          if (event.button === 0) shared.onFocus(id);
        }}
        onKeyDown={openKeyboardContext}
        onDragOver={(event) => {
          if (!event.dataTransfer.types.includes(paneMime) || shared.maximized) return;
          event.preventDefault();
          event.dataTransfer.dropEffect = "move";
          setZone(dropZone(event));
        }}
        onDragLeave={(event) => {
          if (
            !(event.relatedTarget instanceof Node) ||
            !event.currentTarget.contains(event.relatedTarget)
          )
            setZone(null);
        }}
        onDrop={(event) => {
          if (!event.dataTransfer.types.includes(paneMime) || shared.maximized) return;
          event.preventDefault();
          shared.onDrop(event.dataTransfer.getData(paneMime), id, dropZone(event));
          setZone(null);
        }}
      >
        <div
          className="pane-header"
          draggable={!shared.maximized && !editing}
          onDragStart={(event) => {
            event.dataTransfer.setData(paneMime, id);
            event.dataTransfer.effectAllowed = "move";
          }}
          onDragEnd={() => setZone(null)}
          onClick={(event) => {
            if (event.target instanceof Element && !event.target.closest("button, input"))
              shared.onView(session, "focus");
          }}
        >
          <span className="pane-lead" title={presetName[sessionPreset(session)]}>
            <SessionStatus session={session} />
            <PresetIcon preset={sessionPreset(session)} />
          </span>
          {editing ? (
            <TitleEditor
              name={session.title}
              label="Pane title"
              onCancel={() => {
                setEditing(false);
                shared.onView(session, "focus");
              }}
              onSave={(title) => {
                setEditing(false);
                void shared
                  .onRename(session, title)
                  .catch((cause: unknown) => shared.onError(errorMessage(cause)));
                shared.onView(session, "focus");
              }}
            />
          ) : (
            <button
              type="button"
              className="pane-label"
              title={session.title}
              aria-label={`Edit pane title: ${session.title}`}
              onClick={() => setEditing(true)}
            >
              {session.title}
            </button>
          )}
          {session.branch && !editing && (
            <span className="pane-branch" title={session.branch}>
              {session.branch}
            </span>
          )}
          <div className="pane-controls">
            {!isLive(session) && (
              <IconButton label="Restart session" onClick={() => shared.onRestart(session)}>
                <RotateCcw />
              </IconButton>
            )}
            <IconButton
              label="Split right"
              title={`Split right (${shared.keys("splitRight")})`}
              onClick={() => shared.onSplit(id, "horizontal")}
            >
              <SplitSquareHorizontal />
            </IconButton>
            {maximized && (
              <IconButton label="Restore pane" onClick={() => shared.onMaximize(id)}>
                <Minimize2 />
              </IconButton>
            )}
            <IconButton label="Close pane" onClick={() => shared.onClose(id)}>
              <X />
            </IconButton>
          </div>
        </div>
        <TerminalView
          session={session}
          transport={shared.transport}
          connection={shared.connection}
          appearance={shared.appearance}
          fontSize={shared.paneFontSizes[id] ?? shared.appearance.fontSize}
          allowWebgl={shared.allowWebgl}
          theme={shared.theme}
          request={shared.request}
          onFocus={() => shared.onFocus(id)}
          onError={shared.onError}
          onFile={(path) => shared.onFile(session, path)}
        />
        {zone && <span className={"pane-drop pane-drop-" + zone} />}
      </ContextMenu.Trigger>
      <ContextActions items={menu} />
    </ContextMenu.Root>
  );
}

function SplitNode({ node, shared }: { node: SplitLayoutNode; shared: Shared }) {
  if (node.type === "leaf") {
    const session = shared.sessions.find((item) => item.id === node.sessionId);
    return session ? <Pane id={node.paneId} session={session} shared={shared} /> : null;
  }
  const horizontal = node.direction === "horizontal";
  return (
    <div
      className={"split-node " + (horizontal ? "split-horizontal" : "split-vertical")}
      style={{ "--ratio": node.ratio } as CSSProperties}
    >
      <SplitNode node={node.first} shared={shared} />
      <ResizeHandle
        axis={horizontal ? "x" : "y"}
        label={horizontal ? "Resize columns" : "Resize rows"}
        value={node.ratio}
        min={0.12}
        max={0.88}
        step={0.02}
        onPreview={(ratio, handle) =>
          handle.parentElement?.style.setProperty("--ratio", String(ratio))
        }
        onCommit={(ratio) => shared.onResize(node.splitId, ratio)}
        onReset={() => shared.onResize(node.splitId, 0.5)}
      />
      <SplitNode node={node.second} shared={shared} />
    </div>
  );
}

export function SplitWorkspace({ layout, ...shared }: Omit<Shared, "active"> & { layout: Layout }) {
  return layout.root ? (
    <div className="split-workspace" data-maximized={Boolean(shared.maximized)}>
      <SplitNode node={layout.root} shared={{ ...shared, active: layout.focus }} />
    </div>
  ) : null;
}
