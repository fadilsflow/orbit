import type { LocalProject, LocalSession } from "@orbit/contracts/ade";
import type { TerminalAgent } from "@orbit/contracts/domain";
import {
  isTaskAgentSession,
  taskLabels,
  taskPriorities,
  type LocalTask,
  type ProviderCapability,
  type TaskPriority,
  type WorkflowState,
} from "@orbit/contracts/tasks";
import { useRef, useState, type FormEvent } from "react";
import { Field, isLive, Modal, presetName, sessionPreset } from "../chrome.tsx";

const markdownFormats: ReadonlyArray<{
  label: string;
  before: string;
  after: string;
  title: string;
}> = [
  { label: "¶", before: "", after: "", title: "Paragraph" },
  { label: "H1", before: "# ", after: "", title: "Heading 1" },
  { label: "H2", before: "## ", after: "", title: "Heading 2" },
  { label: "H3", before: "### ", after: "", title: "Heading 3" },
  { label: "B", before: "**", after: "**", title: "Bold" },
  { label: "I", before: "*", after: "*", title: "Italic" },
  { label: "S", before: "~~", after: "~~", title: "Strikethrough" },
  { label: "☷", before: "- ", after: "", title: "Bullet list" },
  { label: "1.", before: "1. ", after: "", title: "Numbered list" },
  { label: "☑", before: "- [ ] ", after: "", title: "Checklist item" },
  { label: "❞", before: "> ", after: "", title: "Quote" },
  { label: "↗", before: "[", after: "](url)", title: "Link" },
  { label: "▧", before: "![", after: "](image-url)", title: "Image" },
  { label: "<>", before: "`", after: "`", title: "Inline code" },
];

export function NewTaskDialog({
  projects,
  states,
  defaultProjectId,
  defaultStatus,
  assignees,
  onCreate,
  onClose,
}: {
  projects: ReadonlyArray<LocalProject>;
  states: ReadonlyArray<WorkflowState>;
  defaultProjectId: string;
  defaultStatus: string;
  assignees: ReadonlyArray<string>;
  onCreate: (input: {
    projectId: string;
    title: string;
    description: string;
    status: string;
    priority: TaskPriority;
    assignee: string;
    label: string;
  }) => Promise<void>;
  onClose: () => void;
}) {
  const activeProjects = projects.filter((project) => !project.archived);
  const [projectId, setProjectId] = useState(
    activeProjects.some((p) => p.id === defaultProjectId)
      ? defaultProjectId
      : (activeProjects[0]?.id ?? ""),
  );
  const [title, setTitle] = useState("");
  const [description, setDescription] = useState("");
  const [label, setLabel] = useState("");
  const [assignee, setAssignee] = useState("Unassigned");
  const [status, setStatus] = useState(defaultStatus || "Todo");
  const [priority, setPriority] = useState<TaskPriority>("Medium");
  const [pending, setPending] = useState(false);
  const [error, setError] = useState("");
  const descRef = useRef<HTMLTextAreaElement>(null);

  const applyFormat = (before: string, after: string) => {
    const el = descRef.current;
    if (!el) return;
    const start = el.selectionStart;
    const end = el.selectionEnd;
    const next =
      description.slice(0, start) +
      before +
      description.slice(start, end) +
      after +
      description.slice(end);
    setDescription(next);
    requestAnimationFrame(() => {
      el.focus();
      const cursor = start + before.length + (end - start) + after.length;
      el.setSelectionRange(cursor, cursor);
    });
  };

  const submit = (event?: FormEvent) => {
    event?.preventDefault();
    if (!projectId) {
      setError("Add a project before creating a task.");
      return;
    }
    if (!title.trim()) {
      setError("Title is required.");
      return;
    }
    setPending(true);
    setError("");
    void onCreate({
      projectId,
      title: title.trim(),
      description,
      status,
      priority,
      assignee: assignee.trim() || "Unassigned",
      label: label === "None" ? "" : label,
    }).then(onClose, (cause: unknown) => {
      setError(cause instanceof Error ? cause.message : String(cause));
      setPending(false);
    });
  };

  return (
    <Modal title="New task" onClose={() => !pending && onClose()} className="tasks-dialog-wide">
      <form
        className="modal-form"
        onSubmit={submit}
        onKeyDown={(event) => {
          if ((event.metaKey || event.ctrlKey) && event.key === "Enter") {
            event.preventDefault();
            submit();
          }
        }}
      >
        <Field label="Project">
          <select value={projectId} onChange={(e) => setProjectId(e.target.value)} required>
            {activeProjects.map((project) => (
              <option key={project.id} value={project.id}>
                {project.name}
              </option>
            ))}
          </select>
        </Field>
        <Field label="Title">
          <input
            autoFocus
            value={title}
            onChange={(e) => setTitle(e.target.value)}
            required
            maxLength={200}
            placeholder="Short summary"
          />
        </Field>
        <div className="field">
          <span>
            Description <small style={{ display: "inline" }}>(optional, markdown)</small>
          </span>
          <div className="tasks-editor">
            <div className="tasks-formatbar" role="toolbar" aria-label="Markdown formatting">
              {markdownFormats.map((fmt) => (
                <button
                  key={fmt.label}
                  type="button"
                  title={fmt.title}
                  onClick={() => applyFormat(fmt.before, fmt.after)}
                >
                  {fmt.label}
                </button>
              ))}
            </div>
            <textarea
              ref={descRef}
              value={description}
              onChange={(e) => setDescription(e.target.value)}
              placeholder="What's going on?"
              rows={6}
            />
          </div>
        </div>
        <div className="tasks-form-grid">
          <Field label="Labels">
            <select value={label || "None"} onChange={(e) => setLabel(e.target.value)}>
              <option value="None">None</option>
              {taskLabels.map((item) => (
                <option key={item} value={item}>
                  {item}
                </option>
              ))}
            </select>
          </Field>
          <Field label="Assignee">
            <input
              list="orbit-task-assignees"
              value={assignee}
              onChange={(e) => setAssignee(e.target.value)}
              placeholder="Unassigned"
            />
            <datalist id="orbit-task-assignees">
              {assignees.map((name) => (
                <option key={name} value={name} />
              ))}
            </datalist>
          </Field>
          <Field label="Status">
            <select value={status} onChange={(e) => setStatus(e.target.value)}>
              {states.map((state) => (
                <option key={state.id} value={state.name}>
                  {state.name}
                </option>
              ))}
            </select>
          </Field>
          <Field label="Priority">
            <select value={priority} onChange={(e) => setPriority(e.target.value as TaskPriority)}>
              {taskPriorities.map((item) => (
                <option key={item} value={item}>
                  {item}
                </option>
              ))}
            </select>
          </Field>
        </div>
        <span className="tasks-agent-sub">⌘ Enter to submit.</span>
        {error && (
          <div className="tasks-error-banner" role="alert">
            {error}
          </div>
        )}
        <div className="form-actions">
          <button type="button" className="tasks-outline-btn" onClick={onClose} disabled={pending}>
            Cancel
          </button>
          <button type="submit" className="tasks-primary-btn" disabled={pending || !projectId}>
            {pending ? "Creating…" : "Create task"}
          </button>
        </div>
      </form>
    </Modal>
  );
}

export function StartAgentDialog({
  task,
  project,
  branch,
  hasExistingSessions,
  hasConcurrentAgent,
  providers,
  onStart,
  onClose,
}: {
  task: LocalTask;
  project: LocalProject;
  branch: string;
  hasExistingSessions: boolean;
  hasConcurrentAgent: boolean;
  providers: ReadonlyArray<ProviderCapability>;
  onStart: (input: {
    provider: TerminalAgent;
    instructions: string;
    includeContext: boolean;
    moveToInProgress: boolean;
  }) => Promise<void>;
  onClose: () => void;
}) {
  const firstAvailable = providers.find((item) => item.available)?.provider ?? "codex";
  const [provider, setProvider] = useState<TerminalAgent>(firstAvailable);
  const [instructions, setInstructions] = useState("");
  const [includeContext, setIncludeContext] = useState(true);
  const [moveToInProgress, setMoveToInProgress] = useState(task.status !== "Done");
  const [pending, setPending] = useState(false);
  const [error, setError] = useState("");

  const activeProvider = providers.find((item) => item.provider === provider);

  const submit = (event?: FormEvent) => {
    event?.preventDefault();
    if (activeProvider && !activeProvider.available) {
      setError(
        `${activeProvider.label} CLI (${activeProvider.executable}) is not available on PATH. Configure its path in Settings.`,
      );
      return;
    }
    setPending(true);
    setError("");
    void onStart({ provider, instructions, includeContext, moveToInProgress }).then(
      onClose,
      (cause: unknown) => {
        setError(cause instanceof Error ? cause.message : String(cause));
        setPending(false);
      },
    );
  };

  return (
    <Modal
      title={hasExistingSessions ? "New agent session" : "Start task"}
      onClose={() => !pending && onClose()}
      className="tasks-launch-dialog"
    >
      <form
        className="modal-form"
        onSubmit={submit}
        onKeyDown={(event) => {
          if ((event.metaKey || event.ctrlKey) && event.key === "Enter") {
            event.preventDefault();
            submit();
          }
        }}
      >
        <div className="tasks-task-context">
          <span className="tasks-agent-sub">◉ {task.id}</span>
          <strong>{task.title}</strong>
          {task.description && <p>{task.description}</p>}
        </div>
        <Field
          label="Agent"
          {...(activeProvider
            ? {
                hint: activeProvider.available
                  ? activeProvider.resumeNote
                  : `Unavailable: "${activeProvider.executable}" not found on PATH.`,
              }
            : {})}
        >
          <select value={provider} onChange={(e) => setProvider(e.target.value as TerminalAgent)}>
            {providers.map((item) => (
              <option key={item.provider} value={item.provider}>
                {item.label}
                {item.available ? "" : " (unavailable)"}
              </option>
            ))}
          </select>
        </Field>
        <Field label="Additional instructions (optional)">
          <textarea
            value={instructions}
            onChange={(e) => setInstructions(e.target.value)}
            placeholder="Anything the agent should know…"
            rows={3}
          />
        </Field>
        <details>
          <summary style={{ cursor: "pointer", fontSize: 12.5, color: "var(--color-muted)" }}>
            Advanced
          </summary>
          <div style={{ marginTop: 8 }}>
            <label className="tasks-toggle">
              <input
                type="checkbox"
                checked={includeContext}
                onChange={(e) => setIncludeContext(e.target.checked)}
              />
              Include task description and checklist
            </label>
            <label className="tasks-toggle">
              <input
                type="checkbox"
                checked={moveToInProgress}
                onChange={(e) => setMoveToInProgress(e.target.checked)}
              />
              Move task to In progress
            </label>
          </div>
        </details>
        {hasConcurrentAgent && (
          <div className="tasks-warning" role="alert">
            Another agent is running in this working directory. Sessions share the current checkout;
            coordinate edits to avoid conflicts.
          </div>
        )}
        {error && (
          <div className="tasks-error-banner" role="alert">
            {error}
          </div>
        )}
        <div className="tasks-launch-foot">
          <span className="tasks-launch-foot-meta">
            ▣ Local · {project.name} · {branch || "working dir"}
          </span>
          <button type="button" className="tasks-outline-btn" onClick={onClose} disabled={pending}>
            Cancel
          </button>
          <button
            type="submit"
            className="tasks-primary-btn"
            disabled={pending || Boolean(activeProvider && !activeProvider.available)}
          >
            {pending ? "Starting…" : "▷ Start session  ⌘↵"}
          </button>
        </div>
      </form>
    </Modal>
  );
}

export function LinkSessionDialog({
  task,
  projectName,
  sessions,
  onLink,
  onClose,
}: {
  task: LocalTask;
  projectName: string;
  sessions: ReadonlyArray<LocalSession>;
  onLink: (sessionId: string) => Promise<void>;
  onClose: () => void;
}) {
  const [pendingId, setPendingId] = useState<string | null>(null);
  const [error, setError] = useState("");
  const eligible = sessions.filter(
    (item) =>
      item.projectId === task.projectId &&
      !item.linkedTaskId &&
      !item.archived &&
      isTaskAgentSession(item),
  );
  return (
    <Modal title="Link existing session" onClose={onClose} className="tasks-launch-dialog">
      <p className="tasks-agent-sub" style={{ marginTop: 0 }}>
        Available agent sessions in {projectName}
      </p>
      {error && (
        <div className="tasks-error-banner" role="alert">
          {error}
        </div>
      )}
      {eligible.length ? (
        <div>
          {eligible.map((item) => (
            <div className="tasks-agent-row" key={item.id}>
              <span className="tasks-agent-glyph">›_</span>
              <div className="tasks-agent-info">
                <strong>{item.title}</strong>
                <div className="tasks-agent-sub">
                  {presetName[sessionPreset(item)]} · {isLive(item) ? "Running" : "Stopped"}
                </div>
              </div>
              <button
                type="button"
                className="tasks-outline-btn"
                disabled={pendingId === item.id}
                onClick={() => {
                  setPendingId(item.id);
                  setError("");
                  void onLink(item.id).then(onClose, (cause: unknown) => {
                    setError(cause instanceof Error ? cause.message : String(cause));
                    setPendingId(null);
                  });
                }}
              >
                {pendingId === item.id ? "Linking…" : "Link"}
              </button>
            </div>
          ))}
        </div>
      ) : (
        <p className="tasks-empty" style={{ padding: "24px 12px" }}>
          No unlinked agent sessions in this project.
        </p>
      )}
    </Modal>
  );
}

export function SessionActionsDialog({
  session,
  linked,
  onRename,
  onStop,
  onUnlink,
  onArchive,
  onClose,
}: {
  session: LocalSession;
  linked: boolean;
  onRename: (name: string) => Promise<void>;
  onStop: () => Promise<void>;
  onUnlink: () => Promise<void>;
  onArchive: (archived: boolean) => Promise<void>;
  onClose: () => void;
}) {
  const [name, setName] = useState(session.title);
  const [pending, setPending] = useState(false);
  const [error, setError] = useState("");
  const run = (work: Promise<void>) => {
    setPending(true);
    setError("");
    void work.then(onClose, (cause: unknown) => {
      setError(cause instanceof Error ? cause.message : String(cause));
      setPending(false);
    });
  };
  return (
    <Modal
      title="Session actions"
      onClose={() => !pending && onClose()}
      className="tasks-launch-dialog"
    >
      <p className="tasks-agent-sub" style={{ marginTop: 0 }}>
        {presetName[sessionPreset(session)]} · {isLive(session) ? "Running" : "Stopped"}
        {session.nativeSessionId
          ? ` · ${session.nativeSessionId.slice(0, 12)}…`
          : " · No native ID"}
      </p>
      <Field label="Name">
        <input value={name} onChange={(e) => setName(e.target.value)} maxLength={100} />
      </Field>
      {error && (
        <div className="tasks-error-banner" role="alert">
          {error}
        </div>
      )}
      <div className="form-actions" style={{ marginTop: 16, flexWrap: "wrap" }}>
        <button
          type="button"
          className="tasks-outline-btn"
          disabled={pending || !name.trim()}
          onClick={() => run(onRename(name.trim()))}
        >
          Save name
        </button>
        {isLive(session) && (
          <button
            type="button"
            className="tasks-outline-btn"
            disabled={pending}
            onClick={() => run(onStop())}
          >
            Stop
          </button>
        )}
        {linked && (
          <button
            type="button"
            className="tasks-outline-btn"
            disabled={pending}
            onClick={() => run(onUnlink())}
          >
            Unlink
          </button>
        )}
        <button
          type="button"
          className="tasks-outline-btn"
          disabled={pending}
          onClick={() => {
            if (!session.archived && isLive(session)) {
              setError("Stop the session before archiving.");
              return;
            }
            run(onArchive(!session.archived));
          }}
        >
          {session.archived ? "Restore" : "Archive"}
        </button>
      </div>
    </Modal>
  );
}

export function ResumeRecoveryDialog({
  session,
  needsId,
  concurrent,
  initialError,
  onResume,
  onStartNew,
  onClose,
}: {
  session: LocalSession;
  needsId: boolean;
  concurrent: boolean;
  initialError: string;
  onResume: (options: { nativeSessionId?: string; allowConcurrent?: boolean }) => Promise<void>;
  onStartNew?: () => void;
  onClose: () => void;
}) {
  const [nativeId, setNativeId] = useState(session.nativeSessionId ?? session.resume?.id ?? "");
  const [allowConcurrent, setAllowConcurrent] = useState(false);
  const [pending, setPending] = useState(false);
  const [error, setError] = useState(initialError);

  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (needsId && !nativeId.trim()) {
      setError("Enter a valid native session ID to resume.");
      return;
    }
    if (concurrent && !allowConcurrent) {
      setError("Confirm running concurrently in the same working directory.");
      return;
    }
    setPending(true);
    setError("");
    void onResume({
      ...(nativeId.trim() ? { nativeSessionId: nativeId.trim() } : {}),
      ...(concurrent ? { allowConcurrent: true } : {}),
    }).then(onClose, (cause: unknown) => {
      setError(cause instanceof Error ? cause.message : String(cause));
      setPending(false);
    });
  };

  return (
    <Modal
      title={`Resume ${presetName[sessionPreset(session)]}`}
      description="Orbit never starts a new conversation silently when native resume cannot proceed."
      onClose={() => !pending && onClose()}
      className="tasks-launch-dialog"
    >
      <form className="modal-form" onSubmit={submit}>
        {needsId && (
          <Field label="Native session ID">
            <input
              autoFocus
              value={nativeId}
              onChange={(e) => setNativeId(e.target.value)}
              placeholder="Paste conversation / session ID"
              spellCheck={false}
            />
          </Field>
        )}
        {concurrent && (
          <div className="tasks-warning">
            Another agent session is currently running in this working directory.
            <label className="tasks-toggle" style={{ marginTop: 6 }}>
              <input
                type="checkbox"
                checked={allowConcurrent}
                onChange={(e) => setAllowConcurrent(e.target.checked)}
              />
              Resume anyway in the same checkout
            </label>
          </div>
        )}
        {error && (
          <div className="tasks-error-banner" role="alert">
            {error}
          </div>
        )}
        <div className="form-actions" style={{ flexWrap: "wrap" }}>
          {onStartNew && (
            <button
              type="button"
              className="tasks-ghost-btn"
              style={{ marginRight: "auto" }}
              onClick={() => {
                onClose();
                onStartNew();
              }}
            >
              Start a new session instead
            </button>
          )}
          <button type="button" className="tasks-outline-btn" onClick={onClose} disabled={pending}>
            Cancel
          </button>
          <button type="submit" className="tasks-primary-btn" disabled={pending}>
            {pending ? "Resuming…" : "▷ Resume session"}
          </button>
        </div>
      </form>
    </Modal>
  );
}

export function SessionHistoryDialog({
  taskId,
  sessions,
  onOpen,
  onResume,
  onRestore,
  onManage,
  onClose,
}: {
  taskId?: string;
  sessions: ReadonlyArray<LocalSession>;
  onOpen: (session: LocalSession) => void;
  onResume: (session: LocalSession) => void;
  onRestore: (session: LocalSession) => Promise<void>;
  onManage: (session: LocalSession) => void;
  onClose: () => void;
}) {
  const list = sessions
    .filter((item) => isTaskAgentSession(item) && (!taskId || item.linkedTaskId === taskId))
    .sort((a, b) => {
      const ta = Date.parse(a.lastUsedAt ?? a.updatedAt) || 0;
      const tb = Date.parse(b.lastUsedAt ?? b.updatedAt) || 0;
      return tb - ta;
    });
  return (
    <Modal
      title={taskId ? `Archived & session history · ${taskId}` : "Agent session history"}
      onClose={onClose}
      className="tasks-history-dialog"
    >
      {list.length ? (
        <div style={{ maxHeight: "58vh", overflow: "auto" }}>
          {list.map((item) => {
            const live = isLive(item);
            return (
              <div className="tasks-agent-row" key={item.id}>
                <span className="tasks-agent-glyph">›_</span>
                <div className="tasks-agent-info">
                  <strong>{item.title}</strong>
                  <div className="tasks-agent-sub">
                    {presetName[sessionPreset(item)]} · {item.branch || "working dir"}
                    {item.linkedTaskId ? ` · ${item.linkedTaskId}` : ""}
                    {item.archived ? " · Archived" : ""}
                    {item.nativeSessionId ? ` · ${item.nativeSessionId.slice(0, 8)}` : ""}
                  </div>
                  <div
                    className="tasks-agent-status"
                    style={{ color: live ? "#89d185" : "var(--color-muted)" }}
                  >
                    {live ? "● Running" : item.status === "error" ? "! Error" : "○ Stopped"}
                  </div>
                </div>
                {item.archived && (
                  <button
                    type="button"
                    className="tasks-outline-btn"
                    onClick={() => void onRestore(item)}
                  >
                    Restore
                  </button>
                )}
                <button
                  type="button"
                  className="tasks-outline-btn"
                  onClick={() => {
                    onClose();
                    if (live) onOpen(item);
                    else onResume(item);
                  }}
                >
                  {live ? "Open ↗" : "▷ Resume"}
                </button>
                <button
                  type="button"
                  className="tasks-ghost-btn"
                  aria-label={`Manage ${item.title}`}
                  onClick={() => {
                    onClose();
                    onManage(item);
                  }}
                >
                  ···
                </button>
              </div>
            );
          })}
        </div>
      ) : (
        <p className="tasks-empty">No agent sessions recorded yet.</p>
      )}
    </Modal>
  );
}
