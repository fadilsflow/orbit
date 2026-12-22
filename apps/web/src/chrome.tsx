import { WorkspaceIcon } from "./workspace-icons.tsx";
import { ContextMenu } from "@base-ui/react/context-menu";
import { Dialog } from "@base-ui/react/dialog";
import { Menu } from "@base-ui/react/menu";
import { presetLabels, type LocalSession } from "@orbit/contracts/ade";
import type { AgentActivity, TerminalPreset } from "@orbit/contracts/domain";
import { Button } from "@orbit/ui/button";
import { Check, CircleAlert, Command, MoreHorizontal, Pause, X } from "lucide-react";
import type { FormEvent, KeyboardEvent, ReactNode, RefObject } from "react";
import { useRef, useState } from "react";
import antigravityIcon from "./agent-icons/antigravity.png";
import { agentMarks } from "./agent-icons/marks.ts";

export const presetName = presetLabels;
export const sessionPreset = (session: LocalSession) => session.detectedAgent ?? session.preset;

export function PresetIcon({ preset }: { preset: TerminalPreset }) {
  const className = "preset-icon preset-" + preset;
  if (preset === "shell") return <WorkspaceIcon name="terminal" />;
  if (preset === "custom") return <Command className={className} aria-hidden="true" />;
  if (preset === "antigravity")
    return <img src={antigravityIcon} width={14} height={14} className={className} alt="" />;
  if (preset === "opencode")
    return (
      <svg className={className} viewBox="0 0 512 512" aria-hidden="true" fill="currentColor">
        <path d="M320 224V352H192V224H320Z" fillOpacity="0.28" />
        <path fillRule="evenodd" d="M384 416H128V96H384V416ZM320 160H192V352H320V160Z" />
      </svg>
    );
  const mark = agentMarks[preset];
  return (
    <svg className={className} viewBox="0 0 24 24" aria-hidden="true">
      <path d={mark.path} fill={mark.fill} fillRule="evenodd" />
    </svg>
  );
}

export function StatusDot({
  status,
}: {
  status: LocalSession["status"] | "online" | "offline" | "connecting";
}) {
  return <span className={"status-dot " + status} title={status} aria-label={status} />;
}
export const isLive = (session: LocalSession) =>
  session.status === "running" || session.status === "idle";

const activityLabel: Record<AgentActivity, string> = {
  working: "Agent working",
  waiting: "Agent waiting for input",
  done: "Agent turn finished",
  error: "Agent turn failed",
};

export function activeAgentActivity(sessions: ReadonlyArray<LocalSession | undefined>) {
  const activity = sessions
    .filter((session) => session && isLive(session))
    .map((session) => session?.agentActivity);
  return activity.includes("working")
    ? "working"
    : activity.includes("waiting")
      ? "waiting"
      : undefined;
}

export function AgentActivityIndicator({ activity }: { activity: AgentActivity }) {
  const label = activityLabel[activity];
  const Icon = activity === "done" ? Check : activity === "waiting" ? Pause : CircleAlert;
  return (
    <span
      className="agent-activity"
      data-agent-activity={activity}
      title={label}
      role="img"
      aria-label={label}
    >
      {activity !== "working" && <Icon aria-hidden="true" />}
    </span>
  );
}

export function SessionStatus({ session }: { session: LocalSession }) {
  return session.agentActivity && isLive(session) ? (
    <AgentActivityIndicator activity={session.agentActivity} />
  ) : (
    <StatusDot status={session.status} />
  );
}

export function IconButton({
  label,
  children,
  onClick,
  disabled,
  pressed,
  title = label,
}: {
  label: string;
  children: ReactNode;
  onClick: () => void;
  disabled?: boolean;
  pressed?: boolean;
  title?: string;
}) {
  return (
    <Button
      className="icon-button"
      variant="ghost"
      size="sm"
      aria-label={label}
      aria-pressed={pressed}
      title={title}
      onClick={onClick}
      disabled={disabled}
    >
      {children}
    </Button>
  );
}

export type ActionItem = {
  label: string;
  run: () => void;
  icon?: ReactNode;
  disabled?: boolean;
  danger?: boolean;
  shortcut?: string;
};

export function RowMenu({
  label,
  items,
  children,
  contextOnly = false,
}: {
  label: string;
  items: ReadonlyArray<ActionItem>;
  contextOnly?: boolean;
  children: ReactNode;
}) {
  return (
    <ContextMenu.Root>
      <ContextMenu.Trigger className="row-menu-trigger" onKeyDown={openKeyboardContext}>
        {children}
        {!contextOnly && (
          <Menu.Root>
            <Menu.Trigger className="row-menu-button" aria-label={label} title={label}>
              <MoreHorizontal />
            </Menu.Trigger>
            <Menu.Portal>
              <Menu.Positioner sideOffset={5} align="end" className="menu-positioner">
                <Menu.Popup className="menu-popup">
                  {items.map((item) => (
                    <Menu.Item
                      key={item.label}
                      className={item.danger ? "danger" : undefined}
                      disabled={item.disabled}
                      onClick={item.run}
                    >
                      {item.icon}
                      {item.label}
                    </Menu.Item>
                  ))}
                </Menu.Popup>
              </Menu.Positioner>
            </Menu.Portal>
          </Menu.Root>
        )}
      </ContextMenu.Trigger>
      <ContextActions items={items} />
    </ContextMenu.Root>
  );
}

export function ContextActions({ items }: { items: ReadonlyArray<ActionItem> }) {
  return (
    <ContextMenu.Portal>
      <ContextMenu.Positioner className="menu-positioner" sideOffset={4}>
        <ContextMenu.Popup className="menu-popup">
          {items.map((item) => (
            <ContextMenu.Item
              key={item.label}
              className={item.danger ? "danger" : undefined}
              disabled={item.disabled}
              onClick={item.run}
            >
              {item.icon}
              <span>{item.label}</span>
              {item.shortcut && <kbd>{item.shortcut}</kbd>}
            </ContextMenu.Item>
          ))}
        </ContextMenu.Popup>
      </ContextMenu.Positioner>
    </ContextMenu.Portal>
  );
}

export function openKeyboardContext(event: KeyboardEvent<HTMLElement>) {
  if (event.key !== "ContextMenu" && !(event.shiftKey && event.key === "F10")) return;
  event.preventDefault();
  const bounds = event.currentTarget.getBoundingClientRect();
  event.currentTarget.dispatchEvent(
    new MouseEvent("contextmenu", {
      bubbles: true,
      cancelable: true,
      button: 2,
      clientX: bounds.left + 8,
      clientY: bounds.bottom,
    }),
  );
}

export function Modal({
  title,
  description,
  onClose,
  children,
  className = "",
  initialFocus,
}: {
  title: string;
  description?: string;
  onClose: () => void;
  children: ReactNode;
  className?: string;
  initialFocus?: RefObject<HTMLElement | null>;
}) {
  return (
    <Dialog.Root
      open
      onOpenChange={(open) => {
        if (!open) onClose();
      }}
    >
      <Dialog.Portal>
        <Dialog.Backdrop className="modal-backdrop" />
        <Dialog.Popup className={"modal " + className} {...(initialFocus ? { initialFocus } : {})}>
          <div className="modal-title">
            <Dialog.Title>{title}</Dialog.Title>
            <Dialog.Close className="row-menu-button" aria-label="Close dialog">
              <X />
            </Dialog.Close>
          </div>
          {description && <Dialog.Description>{description}</Dialog.Description>}
          {children}
        </Dialog.Popup>
      </Dialog.Portal>
    </Dialog.Root>
  );
}

export function FormModal({
  title,
  description,
  submitLabel,
  children,
  onSubmit,
  onClose,
  destructive,
  focusSubmit,
}: {
  title: string;
  description?: string;
  submitLabel: string;
  children?: ReactNode;
  onSubmit: (data: FormData) => Promise<unknown>;
  onClose: () => void;
  destructive?: boolean;
  focusSubmit?: boolean;
}) {
  const [pending, setPending] = useState(false);
  const [error, setError] = useState("");
  const submitRef = useRef<HTMLButtonElement>(null);
  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    setPending(true);
    setError("");
    void onSubmit(new FormData(event.currentTarget)).then(onClose, (cause: unknown) => {
      setError(cause instanceof Error ? cause.message : String(cause));
      setPending(false);
    });
  };
  return (
    <Modal
      title={title}
      onClose={() => {
        if (!pending) onClose();
      }}
      {...(description ? { description } : {})}
      {...(focusSubmit ? { initialFocus: submitRef } : {})}
    >
      <form onSubmit={submit} className="modal-form">
        {children}
        {error && (
          <div className="inline-error" role="alert">
            {error}
          </div>
        )}
        <div className="form-actions">
          <Button type="button" variant="ghost" onClick={onClose} disabled={pending}>
            Cancel
          </Button>
          <Button
            ref={submitRef}
            type="submit"
            className={destructive ? "danger-button" : "primary"}
            disabled={pending}
          >
            {pending ? "Working…" : submitLabel}
          </Button>
        </div>
      </form>
    </Modal>
  );
}

export function Field({
  label,
  children,
  hint,
}: {
  label: string;
  children: ReactNode;
  hint?: string;
}) {
  return (
    <label className="field">
      <span>{label}</span>
      {children}
      {hint && <small>{hint}</small>}
    </label>
  );
}

export function OrbitMark({ className }: { className?: string }) {
  return (
    <svg className={className} viewBox="0 0 24 24" fill="none" aria-hidden="true">
      <path
        d="M19.083 7.9a8.2 8.2 0 1 1-2.983-2.983"
        stroke="currentColor"
        strokeWidth="2.1"
        strokeLinecap="round"
      />
      <circle cx="12" cy="12" r="2.5" fill="currentColor" />
      <circle cx="17.8" cy="6.2" r="1.8" fill="currentColor" />
    </svg>
  );
}

export function formText(data: FormData, key: string) {
  const value = data.get(key);
  return typeof value === "string" ? value : "";
}
export function shortcutLabel(value: string) {
  if (!/Mac|iPhone|iPad/.test(navigator.platform)) return value.replace("Mod+", "Ctrl+");
  return value
    .replace("Mod+", "⌘")
    .replace("Alt+", "⌥")
    .replace("Shift+", "⇧")
    .replace("ArrowRight", "→")
    .replace("ArrowDown", "↓")
    .replace("Enter", "↵");
}
