import { ContextMenu } from "@base-ui/react/context-menu";
import { Menu } from "@base-ui/react/menu";
import { presets, type LocalSession, type TerminalTab } from "@orbit/contracts/ade";
import type { TerminalPreset } from "@orbit/contracts/domain";
import { panes } from "@orbit/contracts/layout";
import { ChevronDown, Plus, X } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import {
  ContextActions,
  IconButton,
  openKeyboardContext,
  PresetIcon,
  sessionPreset,
  presetName,
  StatusDot,
  activeAgentActivity,
  AgentActivityIndicator,
} from "./chrome.tsx";
import { TitleEditor } from "./title-editor.tsx";

export const paneMime = "application/x-orbit-pane";
const tabMime = "application/x-orbit-terminal-tab";

export function TerminalTabs({
  tabs,
  active,
  editing,
  onEdit,
  renameShortcut,
  sessions,
  shortcut,
  onNew,
  onLaunch,
  onSelect,
  onClose,
  onDrop,
  onRename,
  onDropPane,
}: {
  tabs: ReadonlyArray<TerminalTab>;
  active: string;
  editing: string | null;
  onEdit: (id: string | null) => void;
  renameShortcut: string;
  sessions: ReadonlyArray<LocalSession>;
  shortcut: string;
  onNew: () => void;
  onLaunch: (preset: TerminalPreset) => void;
  onSelect: (id: string) => void;
  onClose: (id: string) => void;
  onDrop: (id: string, target: string, after: boolean) => void;
  onRename: (id: string, title: string) => void;
  onDropPane: (id: string, target: string | null) => void;
}) {
  const strip = useRef<HTMLDivElement>(null);
  const [drop, setDrop] = useState<{ id: string; position: "before" | "after" | "into" }>();

  useEffect(() => {
    strip.current
      ?.querySelector('[aria-selected="true"]')
      ?.scrollIntoView({ inline: "nearest", block: "nearest" });
  }, [active]);
  const sessionById = new Map(sessions.map((session) => [session.id, session]));
  return (
    <div
      className="terminal-tabs"
      onDragOver={(event) => {
        if (event.dataTransfer.types.includes(paneMime)) event.preventDefault();
      }}
      onDrop={(event) => {
        if (!event.dataTransfer.types.includes(paneMime)) return;
        event.preventDefault();
        setDrop(undefined);
        onDropPane(event.dataTransfer.getData(paneMime), null);
      }}
    >
      <div className="terminal-tab-strip" role="tablist" aria-label="Terminal tabs" ref={strip}>
        {tabs.map((tab, index) => {
          const leaves = panes(tab.root);
          const members = leaves.map(({ sessionId }) => sessionById.get(sessionId));
          const first = members[0];
          if (!first) return null;
          const session =
            tab.customTitle || first.titleMode === "manual"
              ? first
              : (members.find((item) => item?.titleMode === "prompt") ?? first);
          const legacyTitle =
            !tab.customTitle &&
            session.titleMode === "prompt" &&
            tab.title === presetName[first.preset];
          const title = legacyTitle ? session.title : (tab.title ?? session.title);
          const activity = activeAgentActivity(members);
          return (
            <ContextMenu.Root key={tab.id}>
              <ContextMenu.Trigger
                className="terminal-tab"
                data-current={tab.id === active}
                data-drop={drop?.id === tab.id ? drop.position : undefined}
                onDragOver={(event) => {
                  if (
                    !event.dataTransfer.types.includes(tabMime) &&
                    !event.dataTransfer.types.includes(paneMime)
                  )
                    return;
                  event.preventDefault();
                  const bounds = event.currentTarget.getBoundingClientRect();
                  setDrop({
                    id: tab.id,
                    position: event.dataTransfer.types.includes(paneMime)
                      ? "into"
                      : event.clientX >= bounds.left + bounds.width / 2
                        ? "after"
                        : "before",
                  });
                }}
                onDragLeave={(event) => {
                  if (
                    !(event.relatedTarget instanceof Node) ||
                    !event.currentTarget.contains(event.relatedTarget)
                  )
                    setDrop(undefined);
                }}
                onDrop={(event) => {
                  if (event.dataTransfer.types.includes(paneMime)) {
                    event.preventDefault();
                    event.stopPropagation();
                    onDropPane(event.dataTransfer.getData(paneMime), tab.id);
                    setDrop(undefined);
                    return;
                  }
                  if (
                    !event.dataTransfer.types.includes(tabMime) &&
                    !event.dataTransfer.types.includes(paneMime)
                  )
                    return;
                  event.preventDefault();
                  const bounds = event.currentTarget.getBoundingClientRect();
                  onDrop(
                    event.dataTransfer.getData(tabMime),
                    tab.id,
                    event.clientX >= bounds.left + bounds.width / 2,
                  );
                  setDrop(undefined);
                }}
              >
                {editing === tab.id ? (
                  <TitleEditor
                    name={title}
                    label="Terminal tab title"
                    onCancel={() => onEdit(null)}
                    onSave={(title) => {
                      onEdit(null);
                      onRename(tab.id, title);
                    }}
                  />
                ) : (
                  <button
                    type="button"
                    role="tab"
                    className="terminal-tab-label"
                    tabIndex={tab.id === active ? 0 : -1}
                    aria-selected={tab.id === active}
                    title={
                      session.detectedAgent && session.detectedAgent !== session.preset
                        ? `${title} · ${presetName[session.detectedAgent]}`
                        : title
                    }
                    draggable
                    onClick={() => onSelect(tab.id)}
                    onDoubleClick={() => onEdit(tab.id)}
                    onAuxClick={(event) => {
                      if (event.button === 1) {
                        event.preventDefault();
                        onClose(tab.id);
                      }
                    }}
                    onDragStart={(event) => {
                      event.dataTransfer.setData(tabMime, tab.id);
                      event.dataTransfer.effectAllowed = "move";
                    }}
                    onDragEnd={() => setDrop(undefined)}
                    onKeyDown={(event) => {
                      openKeyboardContext(event);
                      if (event.key === "F2") {
                        event.preventDefault();
                        onEdit(tab.id);
                      }
                      const target =
                        event.key === "Home"
                          ? tabs[0]
                          : event.key === "End"
                            ? tabs.at(-1)
                            : event.key === "ArrowLeft"
                              ? tabs[(index - 1 + tabs.length) % tabs.length]
                              : event.key === "ArrowRight"
                                ? tabs[(index + 1) % tabs.length]
                                : undefined;
                      if (target) {
                        event.preventDefault();
                        onSelect(target.id);
                      }
                    }}
                  >
                    {activity && <AgentActivityIndicator activity={activity} />}
                    <PresetIcon preset={sessionPreset(session)} />
                    <span>{title}</span>
                    {leaves.length > 1 && (
                      <small title={`${leaves.length} panes`}>{leaves.length}</small>
                    )}
                    {session.status === "error" && <StatusDot status="error" />}
                  </button>
                )}
                <IconButton label={`Close tab ${title}`} onClick={() => onClose(tab.id)}>
                  <X />
                </IconButton>
              </ContextMenu.Trigger>
              <ContextActions
                items={[
                  { label: "Rename tab", shortcut: renameShortcut, run: () => onEdit(tab.id) },
                  { label: "Close tab", run: () => onClose(tab.id) },
                ]}
              />
            </ContextMenu.Root>
          );
        })}
      </div>
      <div className="terminal-tab-actions">
        <IconButton
          label="New shell tab"
          title={shortcut ? `New shell tab (${shortcut})` : "New shell tab"}
          onClick={onNew}
        >
          <Plus />
        </IconButton>
        <Menu.Root>
          <Menu.Trigger
            className="row-menu-button"
            aria-label="Launch preset"
            title="Launch preset"
          >
            <ChevronDown />
          </Menu.Trigger>
          <Menu.Portal>
            <Menu.Positioner className="menu-positioner" sideOffset={5} align="start">
              <Menu.Popup className="menu-popup">
                {presets.map((preset) => (
                  <Menu.Item key={preset} onClick={() => onLaunch(preset)}>
                    <PresetIcon preset={preset} />
                    {presetName[preset]}
                  </Menu.Item>
                ))}
              </Menu.Popup>
            </Menu.Positioner>
          </Menu.Portal>
        </Menu.Root>
      </div>
    </div>
  );
}
