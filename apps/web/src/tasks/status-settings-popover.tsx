import { Popover } from "@base-ui/react/popover";
import {
  workflowStateColors,
  workflowStateIcons,
  workflowStateNamePattern,
  type UpdateWorkflowStateRequest,
  type WorkflowState,
} from "@orbit/contracts/tasks";
import { ArrowDown, ArrowUp, Plus, Settings, Trash2 } from "lucide-react";
import { useEffect, useState, type FormEvent } from "react";
import { StatusIcon } from "./status-icon.tsx";

function StatusRow({
  state,
  isFirst,
  isLast,
  canDelete,
  onUpdate,
  onMove,
  onDelete,
}: {
  state: WorkflowState;
  isFirst: boolean;
  isLast: boolean;
  canDelete: boolean;
  onUpdate: (id: string, patch: UpdateWorkflowStateRequest) => Promise<void>;
  onMove: (direction: -1 | 1) => void;
  onDelete: (id: string) => void;
}) {
  const [name, setName] = useState(state.name);
  const [pickerOpen, setPickerOpen] = useState(false);

  useEffect(() => {
    setName(state.name);
  }, [state.name]);

  const commitName = () => {
    const cleaned = name.trim();
    if (!cleaned || cleaned === state.name) {
      setName(state.name);
      return;
    }
    if (!workflowStateNamePattern.test(cleaned)) {
      setName(state.name);
      return;
    }
    void onUpdate(state.id, { name: cleaned });
  };

  return (
    <div className="tasks-status-mgr-row">
      <span className="tasks-status-mgr-preview">
        <StatusIcon state={state} size={17} />
      </span>
      <input
        className="tasks-status-mgr-input"
        value={name}
        aria-label={`Status name for ${state.name}`}
        maxLength={40}
        onChange={(e) => setName(e.target.value)}
        onBlur={commitName}
        onKeyDown={(e) => {
          if (e.key === "Enter") {
            e.currentTarget.blur();
          } else if (e.key === "Escape") {
            setName(state.name);
            e.currentTarget.blur();
          }
        }}
      />
      <Popover.Root open={pickerOpen} onOpenChange={setPickerOpen}>
        <Popover.Trigger
          className="tasks-status-picker-btn"
          aria-label={`Change color and icon for ${state.name}`}
          title="Change color & icon"
        >
          <StatusIcon state={state} size={17} />
        </Popover.Trigger>
        <Popover.Portal>
          <Popover.Positioner side="left" align="center" sideOffset={10} className="overlay-layer">
            <Popover.Popup
              className="tasks-style-popover"
              aria-label={`Color and icon for ${state.name}`}
            >
              <div className="tasks-style-label">Color</div>
              <div className="tasks-color-grid">
                {workflowStateColors.map((hex) => {
                  const active = state.color.toLowerCase() === hex.toLowerCase();
                  return (
                    <button
                      key={hex}
                      type="button"
                      className={`tasks-color-swatch${active ? " active" : ""}`}
                      aria-label={`Color ${hex}`}
                      aria-pressed={active}
                      onClick={() => void onUpdate(state.id, { color: hex })}
                    >
                      <span style={{ background: hex }} />
                    </button>
                  );
                })}
              </div>
              <div className="tasks-style-label" style={{ marginTop: 14 }}>
                Icon
              </div>
              <div className="tasks-icon-grid">
                {workflowStateIcons.map((icon) => {
                  const active = state.symbol === icon;
                  return (
                    <button
                      key={icon}
                      type="button"
                      className={`tasks-icon-swatch${active ? " active" : ""}`}
                      aria-label={`Icon ${icon}`}
                      aria-pressed={active}
                      onClick={() => void onUpdate(state.id, { symbol: icon })}
                    >
                      <StatusIcon
                        iconOverride={icon}
                        colorOverride="var(--color-foreground)"
                        size={17}
                      />
                    </button>
                  );
                })}
              </div>
            </Popover.Popup>
          </Popover.Positioner>
        </Popover.Portal>
      </Popover.Root>
      <button
        type="button"
        className="tasks-status-mgr-action"
        title="Move up"
        aria-label={`Move ${state.name} up`}
        disabled={isFirst}
        onClick={() => onMove(-1)}
      >
        <ArrowUp />
      </button>
      <button
        type="button"
        className="tasks-status-mgr-action"
        title="Move down"
        aria-label={`Move ${state.name} down`}
        disabled={isLast}
        onClick={() => onMove(1)}
      >
        <ArrowDown />
      </button>
      <button
        type="button"
        className="tasks-status-mgr-action danger"
        title={canDelete ? `Delete ${state.name}` : "At least one status is required"}
        aria-label={`Delete ${state.name}`}
        disabled={!canDelete}
        onClick={() => onDelete(state.id)}
      >
        <Trash2 />
      </button>
    </div>
  );
}

export function StatusSettingsPopover({
  states,
  onAdd,
  onUpdate,
  onReorder,
  onDelete,
}: {
  states: ReadonlyArray<WorkflowState>;
  onAdd: (input: {
    name: string;
    color: string;
    symbol: string;
    isClosed: boolean;
  }) => Promise<void>;
  onUpdate: (id: string, patch: UpdateWorkflowStateRequest) => Promise<void>;
  onReorder: (ids: ReadonlyArray<string>) => Promise<void>;
  onDelete: (id: string) => Promise<void>;
}) {
  const [open, setOpen] = useState(false);
  const [adding, setAdding] = useState(false);
  const [draftName, setDraftName] = useState("");
  const [draftClosed, setDraftClosed] = useState(false);
  const [error, setError] = useState("");

  const move = (index: number, direction: -1 | 1) => {
    const target = index + direction;
    if (target < 0 || target >= states.length) return;
    const ids = states.map((item) => item.id);
    const [moved] = ids.splice(index, 1);
    if (!moved) return;
    ids.splice(target, 0, moved);
    void onReorder(ids);
  };

  const submitAdd = (event: FormEvent) => {
    event.preventDefault();
    const cleaned = draftName.trim();
    if (!workflowStateNamePattern.test(cleaned)) {
      setError("Use letters, numbers, spaces, underscores, or hyphens (1–40 chars).");
      return;
    }
    if (states.some((item) => item.name.toLowerCase() === cleaned.toLowerCase())) {
      setError(`"${cleaned}" already exists.`);
      return;
    }
    setError("");
    void onAdd({
      name: cleaned,
      color: "#9d9d9d",
      symbol: "circle",
      isClosed: draftClosed,
    }).then(
      () => {
        setDraftName("");
        setDraftClosed(false);
        setAdding(false);
      },
      (cause: unknown) => setError(cause instanceof Error ? cause.message : String(cause)),
    );
  };

  return (
    <Popover.Root
      open={open}
      onOpenChange={(next) => {
        setOpen(next);
        if (!next) {
          setAdding(false);
          setDraftName("");
          setError("");
        }
      }}
    >
      <Popover.Trigger
        className="tasks-ghost-btn tasks-icon-only-btn"
        aria-label="Manage workflow statuses"
        title="Manage workflow statuses"
      >
        <Settings />
      </Popover.Trigger>
      <Popover.Portal>
        <Popover.Positioner side="bottom" align="end" sideOffset={6} className="overlay-layer">
          <Popover.Popup className="tasks-status-mgr-popover" aria-label="Manage statuses">
            <div className="tasks-status-mgr-head">Statuses</div>
            <div className="tasks-status-mgr-list">
              {states.map((state, index) => (
                <StatusRow
                  key={state.id}
                  state={state}
                  isFirst={index === 0}
                  isLast={index === states.length - 1}
                  canDelete={states.length > 1}
                  onUpdate={onUpdate}
                  onMove={(dir) => move(index, dir)}
                  onDelete={(id) => void onDelete(id)}
                />
              ))}
            </div>
            {error && (
              <div className="tasks-error-banner" role="alert">
                {error}
              </div>
            )}
            {adding ? (
              <form className="tasks-status-add-form" onSubmit={submitAdd}>
                <input
                  autoFocus
                  value={draftName}
                  placeholder="New status name…"
                  aria-label="New status name"
                  maxLength={40}
                  onChange={(e) => setDraftName(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === "Escape") {
                      setAdding(false);
                      setDraftName("");
                      setError("");
                    }
                  }}
                />
                <label className="tasks-toggle" style={{ fontSize: 11.5 }}>
                  <input
                    type="checkbox"
                    checked={draftClosed}
                    onChange={(e) => setDraftClosed(e.target.checked)}
                  />
                  Closed state
                </label>
                <div style={{ display: "flex", gap: 6, justifyContent: "flex-end" }}>
                  <button
                    type="button"
                    className="tasks-ghost-btn"
                    onClick={() => {
                      setAdding(false);
                      setDraftName("");
                      setError("");
                    }}
                  >
                    Cancel
                  </button>
                  <button type="submit" className="tasks-primary-btn">
                    Add
                  </button>
                </div>
              </form>
            ) : (
              <button
                type="button"
                className="tasks-status-add-btn"
                onClick={() => {
                  setError("");
                  setAdding(true);
                }}
              >
                <Plus style={{ width: 14, height: 14 }} /> Add status
              </button>
            )}
          </Popover.Popup>
        </Popover.Positioner>
      </Popover.Portal>
    </Popover.Root>
  );
}
