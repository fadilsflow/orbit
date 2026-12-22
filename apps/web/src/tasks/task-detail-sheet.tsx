import type { LocalProject, LocalSession } from "@orbit/contracts/ade";
import {
  taskPriorities,
  type LocalTask,
  type TaskPriority,
  type UpdateTaskRequest,
  type WorkflowState,
} from "@orbit/contracts/tasks";
import {
  ArrowDown,
  ArrowUp,
  Maximize2,
  Minimize2,
  MoreHorizontal,
  Play,
  Plus,
  Trash2,
  X,
} from "lucide-react";
import { useEffect, useState } from "react";
import { isLive, presetName, sessionPreset } from "../chrome.tsx";
import { StatusIcon } from "./status-icon.tsx";

export function TaskDetailSheet({
  task,
  project,
  states,
  assignees,
  linkedSessions,
  hasArchivedSessions,
  expanded,
  canPrev,
  canNext,
  sessionError,
  onPrev,
  onNext,
  onToggleExpand,
  onClose,
  onUpdate,
  onAddCheck,
  onToggleCheck,
  onDeleteCheck,
  onAddNote,
  onDelete,
  onContinueLast,
  onStartNew,
  onLinkExisting,
  onOpenSession,
  onResumeSession,
  onManageSession,
  onShowHistory,
}: {
  task: LocalTask;
  project: LocalProject | undefined;
  states: ReadonlyArray<WorkflowState>;
  assignees: ReadonlyArray<string>;
  linkedSessions: ReadonlyArray<LocalSession>;
  hasArchivedSessions: boolean;
  expanded: boolean;
  canPrev: boolean;
  canNext: boolean;
  sessionError: string;
  onPrev: () => void;
  onNext: () => void;
  onToggleExpand: () => void;
  onClose: () => void;
  onUpdate: (patch: UpdateTaskRequest) => Promise<void>;
  onAddCheck: (text: string) => Promise<void>;
  onToggleCheck: (checkId: string, done: boolean) => Promise<void>;
  onDeleteCheck: (checkId: string) => Promise<void>;
  onAddNote: (text: string) => Promise<void>;
  onDelete: () => void;
  onContinueLast: (session: LocalSession) => void;
  onStartNew: () => void;
  onLinkExisting: () => void;
  onOpenSession: (session: LocalSession) => void;
  onResumeSession: (session: LocalSession) => void;
  onManageSession: (session: LocalSession) => void;
  onShowHistory: () => void;
}) {
  const [title, setTitle] = useState(task.title);
  const [editingDesc, setEditingDesc] = useState(false);
  const [desc, setDesc] = useState(task.description);
  const [nextAction, setNextAction] = useState(task.nextAction);
  const [dueDate, setDueDate] = useState(task.dueDate);
  const [label, setLabel] = useState(task.label);
  const [blockReason, setBlockReason] = useState(task.blockReason);
  const [checkDraft, setCheckDraft] = useState("");
  const [noteDraft, setNoteDraft] = useState("");
  const [notesOpen, setNotesOpen] = useState(false);

  useEffect(() => {
    setTitle(task.title);
    setDesc(task.description);
    setNextAction(task.nextAction);
    setDueDate(task.dueDate);
    setLabel(task.label);
    setBlockReason(task.blockReason);
    setEditingDesc(false);
  }, [
    task.id,
    task.title,
    task.description,
    task.nextAction,
    task.dueDate,
    task.label,
    task.blockReason,
  ]);

  const currentState = states.find((state) => state.name === task.status);
  const lastSession = linkedSessions[0];

  const commitTitle = () => {
    const cleaned = title.trim();
    if (!cleaned) {
      setTitle(task.title);
      return;
    }
    if (cleaned !== task.title) void onUpdate({ title: cleaned });
  };

  const commitDesc = () => {
    setEditingDesc(false);
    if (desc !== task.description) void onUpdate({ description: desc });
  };

  return (
    <>
      <div className="tasks-sheet-shade" onClick={onClose} aria-hidden="true" />
      <aside
        className={`tasks-detail${expanded ? " expanded" : ""}`}
        aria-label={`Task ${task.id}`}
      >
        <div className="tasks-detail-top">
          <span className="tasks-detail-top-crumb">
            {project?.name ?? task.projectId} / {task.id}
          </span>
          <span className="tasks-head-spacer" />
          <button
            type="button"
            className="tasks-ghost-btn"
            title="Previous task"
            aria-label="Previous task"
            disabled={!canPrev}
            onClick={onPrev}
          >
            <ArrowUp />
          </button>
          <button
            type="button"
            className="tasks-ghost-btn"
            title="Next task"
            aria-label="Next task"
            disabled={!canNext}
            onClick={onNext}
          >
            <ArrowDown />
          </button>
          <button
            type="button"
            className="tasks-ghost-btn"
            title={expanded ? "Restore sheet" : "Expand sheet"}
            aria-label={expanded ? "Restore sheet" : "Expand sheet"}
            onClick={onToggleExpand}
          >
            {expanded ? <Minimize2 /> : <Maximize2 />}
          </button>
          <button
            type="button"
            className="tasks-ghost-btn"
            title="Close"
            aria-label="Close task detail"
            onClick={onClose}
          >
            <X />
          </button>
        </div>

        <div className="tasks-detail-body">
          <input
            className="tasks-sheet-title"
            value={title}
            aria-label="Task title"
            onChange={(e) => setTitle(e.target.value)}
            onBlur={commitTitle}
            onKeyDown={(e) => {
              if (e.key === "Enter") {
                e.currentTarget.blur();
              } else if (e.key === "Escape") {
                setTitle(task.title);
                e.currentTarget.blur();
              }
            }}
          />

          <div className="tasks-sheet-actions">
            <span className="tasks-status-glyph">
              <StatusIcon state={currentState} size={15} />
            </span>
            <span>{task.status}</span>
            {task.blocked && <span className="tasks-tag overdue">Blocked</span>}
            <span className="tasks-head-spacer" />
            {lastSession ? (
              <>
                <button
                  type="button"
                  className="tasks-primary-btn"
                  onClick={() => onContinueLast(lastSession)}
                >
                  <Play /> Continue last session
                </button>
                <button type="button" className="tasks-outline-btn" onClick={onStartNew}>
                  <Plus /> New session
                </button>
              </>
            ) : (
              <button type="button" className="tasks-primary-btn" onClick={onStartNew}>
                <Play /> Start task
              </button>
            )}
          </div>

          <div className="tasks-sheet-grid">
            <div className="tasks-sheet-main">
              <div className="tasks-sheet-section">
                <h3>Description</h3>
                {editingDesc ? (
                  <div>
                    <textarea
                      autoFocus
                      value={desc}
                      rows={6}
                      onChange={(e) => setDesc(e.target.value)}
                      onBlur={commitDesc}
                      onKeyDown={(e) => {
                        if (e.key === "Escape") {
                          setDesc(task.description);
                          setEditingDesc(false);
                        }
                      }}
                    />
                    <div style={{ display: "flex", gap: 6, marginTop: 6 }}>
                      <button type="button" className="tasks-outline-btn" onMouseDown={commitDesc}>
                        Save description
                      </button>
                    </div>
                  </div>
                ) : (
                  <p
                    className={`tasks-desc-text${task.description ? "" : " empty"}`}
                    tabIndex={0}
                    role="button"
                    aria-label="Edit description"
                    onClick={() => setEditingDesc(true)}
                    onKeyDown={(e) => {
                      if (e.key === "Enter" || e.key === " ") {
                        e.preventDefault();
                        setEditingDesc(true);
                      }
                    }}
                  >
                    {task.description || "Add a description…"}
                  </p>
                )}
              </div>

              <div className="tasks-sheet-section">
                <h3>Acceptance criteria</h3>
                {task.checks.map((item) => (
                  <div className="tasks-check" key={item.id}>
                    <input
                      type="checkbox"
                      checked={item.done}
                      aria-label={item.text}
                      onChange={(e) => void onToggleCheck(item.id, e.target.checked)}
                    />
                    <span className={item.done ? "done" : undefined}>{item.text}</span>
                    <button
                      type="button"
                      className="tasks-check-del"
                      aria-label={`Remove ${item.text}`}
                      onClick={() => void onDeleteCheck(item.id)}
                    >
                      <Trash2 style={{ width: 12.5, height: 12.5 }} />
                    </button>
                  </div>
                ))}
                <input
                  value={checkDraft}
                  placeholder="＋ Add checklist item"
                  aria-label="Add checklist item"
                  style={{ marginTop: 6 }}
                  onChange={(e) => setCheckDraft(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter" && checkDraft.trim()) {
                      e.preventDefault();
                      const value = checkDraft.trim();
                      setCheckDraft("");
                      void onAddCheck(value);
                    }
                  }}
                />
              </div>

              <div className="tasks-sheet-section">
                <h3>Agent sessions</h3>
                {sessionError && (
                  <div className="tasks-error-banner" role="alert">
                    {sessionError}
                  </div>
                )}
                {linkedSessions.length ? (
                  <div>
                    {linkedSessions.map((item) => {
                      const live = isLive(item);
                      return (
                        <div className="tasks-agent-row" key={item.id}>
                          <span className="tasks-agent-glyph">›_</span>
                          <div className="tasks-agent-info">
                            <strong>{item.title}</strong>
                            <div className="tasks-agent-sub">
                              {presetName[sessionPreset(item)]} · {item.branch || "working dir"}
                              {item.nativeSessionId ? ` · ${item.nativeSessionId.slice(0, 8)}` : ""}
                            </div>
                            <div
                              className="tasks-agent-status"
                              style={{ color: live ? "#89d185" : "var(--color-muted)" }}
                            >
                              <span>{live ? "●" : "○"}</span>
                              <span>
                                {item.status === "running"
                                  ? "Running"
                                  : item.status === "idle"
                                    ? "Idle"
                                    : item.status === "error"
                                      ? "Error"
                                      : "Stopped"}
                              </span>
                            </div>
                          </div>
                          <button
                            type="button"
                            className="tasks-outline-btn"
                            onClick={() => (live ? onOpenSession(item) : onResumeSession(item))}
                          >
                            {live ? "Open ↗" : "▷ Resume"}
                          </button>
                          <button
                            type="button"
                            className="tasks-ghost-btn"
                            title="Session actions"
                            aria-label={`Session actions for ${item.title}`}
                            onClick={() => onManageSession(item)}
                          >
                            <MoreHorizontal />
                          </button>
                        </div>
                      );
                    })}
                  </div>
                ) : (
                  <p style={{ color: "var(--color-muted)", margin: 0, fontSize: 12.5 }}>
                    Start an agent with this task’s context, or link an existing session.
                  </p>
                )}
                <div className="tasks-agent-links">
                  <button type="button" className="tasks-ghost-btn" onClick={onLinkExisting}>
                    ↗ Link existing session
                  </button>
                  {hasArchivedSessions && (
                    <button type="button" className="tasks-ghost-btn" onClick={onShowHistory}>
                      Archived sessions
                    </button>
                  )}
                </div>
              </div>

              <div className="tasks-sheet-section">
                <h3>Next action</h3>
                <input
                  value={nextAction}
                  placeholder="What should happen next?"
                  aria-label="Next action"
                  onChange={(e) => setNextAction(e.target.value)}
                  onBlur={() => {
                    if (nextAction !== task.nextAction) void onUpdate({ nextAction });
                  }}
                  onKeyDown={(e) => {
                    if (e.key === "Enter") e.currentTarget.blur();
                  }}
                />
              </div>

              <details
                className="tasks-sheet-section tasks-activity-details"
                open={notesOpen}
                onToggle={(e) => setNotesOpen(e.currentTarget.open)}
              >
                <summary>Activity & notes</summary>
                <div style={{ marginTop: 10 }}>
                  {task.activity.length ? (
                    task.activity.map((entry) => (
                      <div className="tasks-activity-item" key={entry.id}>
                        <span className="tasks-activity-time">
                          {new Date(entry.createdAt).toLocaleString(undefined, {
                            month: "short",
                            day: "numeric",
                            hour: "2-digit",
                            minute: "2-digit",
                          })}
                        </span>
                        <span>{entry.text}</span>
                      </div>
                    ))
                  ) : (
                    <p className="tasks-agent-sub">Task created · Local workspace</p>
                  )}
                  <textarea
                    value={noteDraft}
                    onChange={(e) => setNoteDraft(e.target.value)}
                    placeholder="Leave a progress note…"
                    rows={3}
                    style={{ marginTop: 10 }}
                  />
                  <button
                    type="button"
                    className="tasks-outline-btn"
                    style={{ marginTop: 8 }}
                    disabled={!noteDraft.trim()}
                    onClick={() => {
                      const value = noteDraft.trim();
                      if (!value) return;
                      setNoteDraft("");
                      setNotesOpen(true);
                      void onAddNote(value);
                    }}
                  >
                    Add note
                  </button>
                </div>
              </details>
            </div>

            <aside className="tasks-sheet-props" aria-label="Task properties">
              <h3>Properties</h3>
              <div className="tasks-props-list">
                <span className="tasks-props-label">Status</span>
                <select
                  aria-label="Status"
                  value={task.status}
                  onChange={(e) => void onUpdate({ status: e.target.value })}
                >
                  {states.map((state) => (
                    <option key={state.id} value={state.name}>
                      {state.name}
                    </option>
                  ))}
                </select>

                <span className="tasks-props-label">Priority</span>
                <select
                  aria-label="Priority"
                  value={task.priority}
                  onChange={(e) => void onUpdate({ priority: e.target.value as TaskPriority })}
                >
                  {taskPriorities.map((item) => (
                    <option key={item} value={item}>
                      {item}
                    </option>
                  ))}
                </select>

                <span className="tasks-props-label">Assignee</span>
                <select
                  aria-label="Assignee"
                  value={task.assignee}
                  onChange={(e) => void onUpdate({ assignee: e.target.value })}
                >
                  {assignees.map((name) => (
                    <option key={name} value={name}>
                      {name}
                    </option>
                  ))}
                  {!assignees.includes(task.assignee) && (
                    <option value={task.assignee}>{task.assignee}</option>
                  )}
                </select>

                <span className="tasks-props-label">Due date</span>
                <input
                  aria-label="Due date"
                  value={dueDate}
                  placeholder="e.g. Dec 23"
                  onChange={(e) => setDueDate(e.target.value)}
                  onBlur={() => {
                    if (dueDate !== task.dueDate) void onUpdate({ dueDate });
                  }}
                  onKeyDown={(e) => {
                    if (e.key === "Enter") e.currentTarget.blur();
                  }}
                />

                <span className="tasks-props-label">Label</span>
                <input
                  aria-label="Label"
                  value={label}
                  placeholder="bug, enhancement…"
                  onChange={(e) => setLabel(e.target.value)}
                  onBlur={() => {
                    if (label !== task.label) void onUpdate({ label });
                  }}
                  onKeyDown={(e) => {
                    if (e.key === "Enter") e.currentTarget.blur();
                  }}
                />

                <span className="tasks-props-label">Blocker</span>
                <label className="tasks-props-blocker">
                  <input
                    type="checkbox"
                    checked={task.blocked}
                    onChange={(e) => void onUpdate({ blocked: e.target.checked })}
                  />
                  Blocked
                </label>
                {task.blocked && (
                  <textarea
                    aria-label="Reason for blocker"
                    value={blockReason}
                    placeholder="Reason for blocker"
                    rows={3}
                    onChange={(e) => setBlockReason(e.target.value)}
                    onBlur={() => {
                      if (blockReason !== task.blockReason) void onUpdate({ blockReason });
                    }}
                  />
                )}
              </div>
              <button type="button" className="tasks-delete-btn" onClick={onDelete}>
                Delete task
              </button>
            </aside>
          </div>
        </div>
      </aside>
    </>
  );
}
