import { Popover } from "@base-ui/react/popover";
import { ade, errorMessage } from "@orbit/client-runtime/ade";
import type { LocalProject, LocalSession } from "@orbit/contracts/ade";
import type { TerminalAgent } from "@orbit/contracts/domain";
import {
  isTaskAgentSession,
  taskLabels,
  taskPriorities,
  type LocalTask,
  type ProviderCapability,
  type WorkflowState,
} from "@orbit/contracts/tasks";
import {
  Check,
  ChevronLeft,
  ChevronRight,
  ChevronsUpDown,
  Columns3,
  List,
  ListFilter,
  Plus,
  Search,
  X,
} from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { isLive, Modal } from "../chrome.tsx";
import { StatusIcon } from "./status-icon.tsx";
import { StatusSettingsPopover } from "./status-settings-popover.tsx";
import {
  LinkSessionDialog,
  NewTaskDialog,
  ResumeRecoveryDialog,
  SessionActionsDialog,
  SessionHistoryDialog,
  StartAgentDialog,
} from "./task-dialogs.tsx";
import { TaskDetailSheet } from "./task-detail-sheet.tsx";
import {
  assigneeInitials,
  buildTaskQuery,
  emptyTaskFilters,
  filterTasks,
  formatDueDate,
  isDueOverdue,
  taskLinkedSessions,
  type TaskFilterState,
} from "./task-query.ts";
import "./tasks.css";

type FilterMenuView = "root" | "assignee" | "label" | "priority" | "status";

type DialogState =
  | { type: "new"; status: string }
  | { type: "start"; taskId: string }
  | { type: "link"; taskId: string }
  | { type: "session"; session: LocalSession }
  | { type: "history"; taskId?: string }
  | { type: "delete"; task: LocalTask }
  | {
      type: "resume";
      session: LocalSession;
      needsId: boolean;
      concurrent: boolean;
      initialError: string;
      taskId?: string;
    };

function priorityGlyph(priority: LocalTask["priority"]) {
  if (priority === "Urgent") return { glyph: "!", color: "#f48771" };
  if (priority === "High") return { glyph: "▴", color: "#d7ba7d" };
  return { glyph: "≡", color: "var(--color-muted)" };
}

export function TasksView({
  leading,
  projects,
  sessions,
  activeProjectId,
  initialTaskId,
  onOpenSession,
  onRefreshWorkspace,
  onReport,
}: {
  leading?: ReactNode;
  projects: ReadonlyArray<LocalProject>;
  sessions: ReadonlyArray<LocalSession>;
  activeProjectId: string | null;
  initialTaskId?: string | null;
  onOpenSession: (session: LocalSession) => Promise<void>;
  onRefreshWorkspace: () => Promise<void>;
  onReport: (message: string) => void;
}) {
  const [tasks, setTasks] = useState<ReadonlyArray<LocalTask>>([]);
  const [states, setStates] = useState<ReadonlyArray<WorkflowState>>([]);
  const [providers, setProviders] = useState<ReadonlyArray<ProviderCapability>>([]);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState("");
  const [projectFilter, setProjectFilter] = useState<string>("all");
  const [query, setQuery] = useState("");
  const [filters, setFilters] = useState<TaskFilterState>(emptyTaskFilters);
  const [filterView, setFilterView] = useState<FilterMenuView>("root");
  const [filterSearch, setFilterSearch] = useState("");
  const [projectSearch, setProjectSearch] = useState("");
  const [projectMenuOpen, setProjectMenuOpen] = useState(false);
  const [filterMenuOpen, setFilterMenuOpen] = useState(false);
  const [layoutMode, setLayoutMode] = useState<"list" | "board">("list");
  const [selectedId, setSelectedId] = useState<string | null>(initialTaskId ?? null);
  const [expanded, setExpanded] = useState(false);
  const [dialog, setDialog] = useState<DialogState | null>(null);
  const [dragOverState, setDragOverState] = useState<string | null>(null);
  const [sessionError, setSessionError] = useState("");
  const searchRef = useRef<HTMLInputElement>(null);

  const loadTasks = useCallback(async (signal?: AbortSignal) => {
    try {
      const data = await ade.tasks(undefined, signal);
      if (signal?.aborted) return;
      setTasks(data.tasks);
      setStates(data.states);
      setProviders(data.providers);
      setLoadError("");
    } catch (cause) {
      if (!signal?.aborted) setLoadError(errorMessage(cause));
    } finally {
      if (!signal?.aborted) setLoading(false);
    }
  }, []);

  useEffect(() => {
    const controller = new AbortController();
    void loadTasks(controller.signal);
    return () => controller.abort();
  }, [loadTasks]);

  useEffect(() => {
    if (initialTaskId) setSelectedId(initialTaskId);
  }, [initialTaskId]);

  useEffect(() => {
    const handleKey = (event: KeyboardEvent) => {
      if (dialog) return;
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "f") {
        event.preventDefault();
        event.stopPropagation();
        searchRef.current?.focus();
      } else if (event.key === "Escape" && selectedId && !projectMenuOpen && !filterMenuOpen) {
        setSelectedId(null);
      }
    };
    window.addEventListener("keydown", handleKey, true);
    return () => window.removeEventListener("keydown", handleKey, true);
  }, [dialog, selectedId, projectMenuOpen, filterMenuOpen]);

  const activeProjects = useMemo(() => projects.filter((project) => !project.archived), [projects]);
  const projectsById = useMemo(
    () => new Map(projects.map((project) => [project.id, project])),
    [projects],
  );

  const assignees = useMemo(() => {
    const set = new Set<string>(["Unassigned", "Fadil", "Aldi"]);
    for (const task of tasks) if (task.assignee.trim()) set.add(task.assignee.trim());
    return [...set];
  }, [tasks]);

  const filtered = useMemo(
    () => filterTasks(tasks, query, projectFilter, projectsById, sessions, states),
    [tasks, query, projectFilter, projectsById, sessions, states],
  );

  const orderedIds = useMemo(
    () =>
      states.flatMap((state) =>
        filtered.filter((task) => task.status === state.name).map((task) => task.id),
      ),
    [states, filtered],
  );

  const selectedTask = selectedId ? tasks.find((task) => task.id === selectedId) : undefined;
  const selectedIndex = selectedTask ? orderedIds.indexOf(selectedTask.id) : -1;

  const applyFilter = (next: TaskFilterState) => {
    setFilters(next);
    setQuery((current) => buildTaskQuery(current, next));
  };

  const clearFilters = () => {
    setFilters(emptyTaskFilters);
    setQuery("");
  };

  const replaceTask = (updated: LocalTask) => {
    setTasks((current) => {
      const exists = current.some((item) => item.id === updated.id);
      return exists
        ? current.map((item) => (item.id === updated.id ? updated : item))
        : [...current, updated];
    });
  };

  const updateTask = async (id: string, patch: Parameters<typeof ade.updateTask>[1]) => {
    try {
      const updated = await ade.updateTask(id, patch);
      replaceTask(updated);
    } catch (cause) {
      onReport(errorMessage(cause));
    }
  };

  const openExistingSession = async (session: LocalSession) => {
    setSessionError("");
    try {
      const touched = await ade.openSession(session.id);
      await onRefreshWorkspace();
      await onOpenSession(touched);
    } catch (cause) {
      const message = errorMessage(cause);
      setSessionError(message);
      onReport(message);
    }
  };

  const resumeExistingSession = async (
    session: LocalSession,
    taskId?: string,
    options?: { nativeSessionId?: string; allowConcurrent?: boolean },
  ) => {
    setSessionError("");
    const hasConcurrent = sessions.some(
      (item) =>
        item.id !== session.id &&
        !item.archived &&
        item.cwd === session.cwd &&
        isTaskAgentSession(item) &&
        isLive(item),
    );
    const hasNativeId = Boolean(
      options?.nativeSessionId ?? session.nativeSessionId ?? session.resume?.id,
    );
    if (!hasNativeId || (hasConcurrent && !options?.allowConcurrent)) {
      setDialog({
        type: "resume",
        session,
        needsId: !hasNativeId,
        concurrent: hasConcurrent,
        initialError: !hasNativeId
          ? "No native session ID is recorded for this session. Provide one to resume, or start a new session."
          : "",
        ...(taskId ? { taskId } : {}),
      });
      return;
    }
    try {
      const resumed = await ade.resumeSession(session.id, options);
      await onRefreshWorkspace();
      await onOpenSession(resumed);
    } catch (cause) {
      const message = errorMessage(cause);
      setSessionError(message);
      setDialog({
        type: "resume",
        session,
        needsId: /native session id|valid session id|not found/i.test(message),
        concurrent: /another agent session is running/i.test(message),
        initialError: message,
        ...(taskId ? { taskId } : {}),
      });
    }
  };

  const handleStartSession = async (
    task: LocalTask,
    input: {
      provider: TerminalAgent;
      instructions: string;
      includeContext: boolean;
      moveToInProgress: boolean;
    },
  ) => {
    const result = await ade.startTaskSession(task.id, input);
    replaceTask(result.task);
    await onRefreshWorkspace();
    if (result.concurrentWarning) {
      onReport("Started alongside another live agent in the same working directory.");
    }
    await onOpenSession(result.session);
  };

  const currentProjectLabel =
    projectFilter === "all"
      ? "All projects"
      : (projectsById.get(projectFilter)?.name ?? "All projects");

  const filterValues = (view: FilterMenuView): ReadonlyArray<string> => {
    if (view === "assignee") return ["Any", ...assignees];
    if (view === "label") return ["Any", ...taskLabels, "None"];
    if (view === "priority") return ["Any", ...taskPriorities];
    if (view === "status") return ["Any", ...states.map((state) => state.name)];
    return [];
  };

  const filtersActive =
    filters.state !== "Any" ||
    filters.assignee !== "Any" ||
    filters.label !== "Any" ||
    filters.priority !== "Any" ||
    filters.status !== "Any" ||
    filters.blocked ||
    filters.linked;

  const dialogTask =
    dialog && "taskId" in dialog && dialog.taskId
      ? tasks.find((task) => task.id === dialog.taskId)
      : undefined;

  return (
    <main className="tasks-workspace-shell" aria-label="Tasks workspace">
      <header className="tasks-head">
        {leading}
        <h1>Tasks</h1>
        <Popover.Root
          open={projectMenuOpen}
          onOpenChange={(open) => {
            setProjectMenuOpen(open);
            if (open) setProjectSearch("");
          }}
        >
          <Popover.Trigger className="tasks-project-trigger" aria-label="Filter by project">
            <span>{currentProjectLabel}</span>
            <ChevronsUpDown />
          </Popover.Trigger>
          <Popover.Portal>
            <Popover.Positioner
              side="bottom"
              align="start"
              sideOffset={6}
              className="overlay-layer"
            >
              <Popover.Popup className="tasks-popover wide" aria-label="Select project">
                <input
                  className="tasks-pop-search"
                  placeholder="Search projects…"
                  value={projectSearch}
                  onChange={(e) => setProjectSearch(e.target.value)}
                />
                <button
                  type="button"
                  className="tasks-pop-row"
                  onClick={() => {
                    setProjectFilter("all");
                    setProjectMenuOpen(false);
                  }}
                >
                  <span>All projects</span>
                  {projectFilter === "all" && (
                    <span className="tasks-pop-end">
                      <Check style={{ width: 14, height: 14 }} />
                    </span>
                  )}
                </button>
                {activeProjects
                  .filter((project) =>
                    project.name.toLowerCase().includes(projectSearch.trim().toLowerCase()),
                  )
                  .map((project) => (
                    <button
                      type="button"
                      key={project.id}
                      className="tasks-pop-row"
                      onClick={() => {
                        setProjectFilter(project.id);
                        setProjectMenuOpen(false);
                      }}
                    >
                      <span className="tasks-project-mark">
                        {project.name.slice(0, 2).toUpperCase()}
                      </span>
                      <span style={{ minWidth: 0 }}>
                        {project.name}
                        <span className="tasks-pop-sub">{project.repoPath}</span>
                      </span>
                      {projectFilter === project.id && (
                        <span className="tasks-pop-end">
                          <Check style={{ width: 14, height: 14 }} />
                        </span>
                      )}
                    </button>
                  ))}
              </Popover.Popup>
            </Popover.Positioner>
          </Popover.Portal>
        </Popover.Root>
      </header>

      <div className="tasks-toolbar">
        <button
          type="button"
          className="tasks-primary-btn"
          disabled={!activeProjects.length}
          onClick={() => setDialog({ type: "new", status: "Todo" })}
        >
          <Plus style={{ width: 14, height: 14 }} /> New task
        </button>
        <span className="tasks-toolbar-spacer" />
        <div className="tasks-righttools">
          <Popover.Root
            open={filterMenuOpen}
            onOpenChange={(open) => {
              setFilterMenuOpen(open);
              if (open) {
                setFilterView("root");
                setFilterSearch("");
              }
            }}
          >
            <Popover.Trigger
              className="tasks-outline-btn"
              data-active={filtersActive ? "true" : undefined}
              aria-label="Task filters"
            >
              <ListFilter /> Filters
            </Popover.Trigger>
            <Popover.Portal>
              <Popover.Positioner
                side="bottom"
                align="end"
                sideOffset={6}
                className="overlay-layer"
              >
                <Popover.Popup className="tasks-popover" aria-label="Filters menu">
                  {filterView === "root" ? (
                    <>
                      <div className="tasks-pop-section">
                        <div className="tasks-pop-label">State</div>
                        <div className="tasks-pop-choices">
                          {(["Open", "Closed", "Any"] as const).map((item) => (
                            <button
                              key={item}
                              type="button"
                              className={`tasks-pop-choice${filters.state === item ? " on" : ""}`}
                              onClick={() => applyFilter({ ...filters, state: item })}
                            >
                              {item}
                            </button>
                          ))}
                        </div>
                        <div className="tasks-pop-label" style={{ marginTop: 10 }}>
                          Preset
                        </div>
                        <div className="tasks-pop-choices">
                          <button
                            type="button"
                            className="tasks-pop-choice"
                            onClick={() =>
                              applyFilter({ ...filters, state: "Open", assignee: "Any" })
                            }
                          >
                            Open
                          </button>
                          <button
                            type="button"
                            className="tasks-pop-choice"
                            onClick={() =>
                              applyFilter({ ...filters, state: "Open", assignee: "Fadil" })
                            }
                          >
                            Assigned to me
                          </button>
                        </div>
                      </div>
                      <div className="tasks-pop-section">
                        <div className="tasks-pop-label">Filter tasks</div>
                        {(["assignee", "label", "priority", "status"] as const).map((key) => (
                          <button
                            key={key}
                            type="button"
                            className="tasks-pop-row"
                            onClick={() => {
                              setFilterView(key);
                              setFilterSearch("");
                            }}
                          >
                            <span style={{ textTransform: "capitalize" }}>{key}</span>
                            <span className="tasks-pop-end">
                              {filters[key] !== "Any" ? `${filters[key]} ` : ""}
                              <ChevronRight style={{ width: 13, height: 13, display: "inline" }} />
                            </span>
                          </button>
                        ))}
                        <button
                          type="button"
                          className="tasks-pop-row"
                          onClick={() => applyFilter({ ...filters, blocked: !filters.blocked })}
                        >
                          <span>Blocked</span>
                          <span className="tasks-pop-end">
                            {filters.blocked ? <Check style={{ width: 14, height: 14 }} /> : null}
                          </span>
                        </button>
                        <button
                          type="button"
                          className="tasks-pop-row"
                          onClick={() => applyFilter({ ...filters, linked: !filters.linked })}
                        >
                          <span>Linked agent sessions</span>
                          <span className="tasks-pop-end">
                            {filters.linked ? <Check style={{ width: 14, height: 14 }} /> : null}
                          </span>
                        </button>
                      </div>
                      <button
                        type="button"
                        className="tasks-pop-row"
                        onClick={() => {
                          clearFilters();
                          setFilterMenuOpen(false);
                        }}
                      >
                        Clear filters
                      </button>
                    </>
                  ) : (
                    <>
                      <button
                        type="button"
                        className="tasks-pop-row"
                        onClick={() => setFilterView("root")}
                      >
                        <ChevronLeft style={{ width: 14, height: 14 }} /> Back
                      </button>
                      <input
                        className="tasks-pop-search"
                        placeholder={`Filter ${filterView}…`}
                        value={filterSearch}
                        onChange={(e) => setFilterSearch(e.target.value)}
                        autoFocus
                      />
                      {filterValues(filterView)
                        .filter((value) =>
                          value.toLowerCase().includes(filterSearch.trim().toLowerCase()),
                        )
                        .map((value) => {
                          const active = filters[filterView] === value;
                          return (
                            <button
                              key={value}
                              type="button"
                              className="tasks-pop-row"
                              onClick={() => {
                                applyFilter({ ...filters, [filterView]: value });
                                setFilterView("root");
                              }}
                            >
                              <span>{value}</span>
                              {active && (
                                <span className="tasks-pop-end">
                                  <Check style={{ width: 14, height: 14 }} />
                                </span>
                              )}
                            </button>
                          );
                        })}
                    </>
                  )}
                </Popover.Popup>
              </Popover.Positioner>
            </Popover.Portal>
          </Popover.Root>

          <div className="tasks-searchbox">
            <Search />
            <input
              ref={searchRef}
              value={query}
              placeholder="Search tasks or type a filter…"
              aria-label="Search tasks"
              onChange={(e) => setQuery(e.target.value)}
            />
            {query && (
              <button
                type="button"
                title="Clear filters"
                aria-label="Clear search and filters"
                onClick={clearFilters}
              >
                <X style={{ width: 13, height: 13 }} />
              </button>
            )}
            <kbd>⌘ F</kbd>
          </div>

          <div className="tasks-seg" role="group" aria-label="Layout">
            <button
              type="button"
              className={layoutMode === "list" ? "active" : undefined}
              aria-pressed={layoutMode === "list"}
              onClick={() => setLayoutMode("list")}
            >
              <List /> List
            </button>
            <button
              type="button"
              className={layoutMode === "board" ? "active" : undefined}
              aria-pressed={layoutMode === "board"}
              onClick={() => setLayoutMode("board")}
            >
              <Columns3 /> Board
            </button>
          </div>
          <StatusSettingsPopover
            states={states}
            onAdd={async (input) => {
              const created = await ade.addWorkflowState(input);
              setStates((current) => [...current, created]);
            }}
            onUpdate={async (id, patch) => {
              try {
                const previous = states.find((item) => item.id === id);
                const updated = await ade.updateWorkflowState(id, patch);
                setStates((current) => current.map((item) => (item.id === id ? updated : item)));
                if (previous && previous.name !== updated.name) {
                  setTasks((current) =>
                    current.map((task) =>
                      task.status === previous.name ? { ...task, status: updated.name } : task,
                    ),
                  );
                }
              } catch (cause) {
                onReport(errorMessage(cause));
              }
            }}
            onReorder={async (ids) => {
              try {
                const result = await ade.reorderWorkflowStates(ids);
                setStates(result.states);
              } catch (cause) {
                onReport(errorMessage(cause));
              }
            }}
            onDelete={async (id) => {
              try {
                const result = await ade.deleteWorkflowState(id);
                setStates(result.states);
                if (result.movedCount > 0 && result.movedTo) {
                  await loadTasks();
                  onReport(
                    `Moved ${result.movedCount} task${result.movedCount === 1 ? "" : "s"} to ${result.movedTo}.`,
                  );
                }
              } catch (cause) {
                onReport(errorMessage(cause));
              }
            }}
          />
        </div>
      </div>

      <div className="tasks-body">
        <div className="tasks-content">
          {loading ? (
            <div className="tasks-empty" role="status">
              Loading tasks…
            </div>
          ) : loadError ? (
            <div className="tasks-empty" role="alert">
              <p>{loadError}</p>
              <button
                type="button"
                className="tasks-outline-btn"
                onClick={() => {
                  setLoading(true);
                  void loadTasks();
                }}
              >
                Retry
              </button>
            </div>
          ) : !activeProjects.length ? (
            <div className="tasks-empty">
              Add a local project in the sidebar before creating tasks.
            </div>
          ) : layoutMode === "board" ? (
            <div
              className="tasks-board"
              style={{ "--columns": Math.max(1, states.length) } as React.CSSProperties}
            >
              {states.map((state) => {
                const items = filtered.filter((task) => task.status === state.name);
                return (
                  <div
                    key={state.id}
                    className={`tasks-column${dragOverState === state.name ? " drag-over" : ""}`}
                    onDragOver={(e) => {
                      e.preventDefault();
                      setDragOverState(state.name);
                    }}
                    onDragLeave={() => setDragOverState(null)}
                    onDrop={(e) => {
                      e.preventDefault();
                      setDragOverState(null);
                      const taskId = e.dataTransfer.getData("text/plain");
                      if (taskId) {
                        void updateTask(taskId, { status: state.name });
                      }
                    }}
                  >
                    <div className="tasks-grouphead">
                      <span className="tasks-status-glyph">
                        <StatusIcon state={state} size={15} />
                      </span>
                      <strong>{state.name}</strong>
                      <span className="tasks-head-spacer" />
                      <button
                        type="button"
                        className="tasks-add-inline"
                        title={`Add task to ${state.name}`}
                        aria-label={`Add task to ${state.name}`}
                        onClick={() => setDialog({ type: "new", status: state.name })}
                      >
                        <Plus style={{ width: 14, height: 14 }} />
                      </button>
                    </div>
                    {items.length === 0 ? (
                      <div className="tasks-column-empty">Empty</div>
                    ) : (
                      items.map((task) => {
                        const pr = priorityGlyph(task.priority);
                        const linked = taskLinkedSessions(task.id, sessions);
                        return (
                          <button
                            type="button"
                            key={task.id}
                            draggable
                            className={`tasks-ticket${selectedId === task.id ? " selected" : ""}`}
                            onDragStart={(e) => e.dataTransfer.setData("text/plain", task.id)}
                            onClick={() => {
                              setSessionError("");
                              setSelectedId(task.id);
                            }}
                          >
                            <span className="tasks-ticket-meta">
                              {task.id} · {projectsById.get(task.projectId)?.name ?? task.projectId}
                            </span>
                            <div className="tasks-ticket-title">{task.title}</div>
                            {task.blocked && <span className="tasks-tag overdue">Blocked</span>}
                            <div className="tasks-ticket-foot">
                              <span className="tasks-priority" style={{ color: pr.color }}>
                                {pr.glyph} {task.priority}
                              </span>
                              <span className="tasks-head-spacer" />
                              {linked.length > 0 && (
                                <span className="tasks-linked-glyph" title="Linked agent sessions">
                                  ›_
                                </span>
                              )}
                              <span className="tasks-avatar" title={task.assignee}>
                                {assigneeInitials(task.assignee)}
                              </span>
                            </div>
                          </button>
                        );
                      })
                    )}
                    <button
                      type="button"
                      className="tasks-column-add"
                      title={`New task in ${state.name}`}
                      aria-label={`New task in ${state.name}`}
                      onClick={() => setDialog({ type: "new", status: state.name })}
                    >
                      <Plus style={{ width: 15, height: 15 }} />
                    </button>
                  </div>
                );
              })}
            </div>
          ) : (
            <>
              {states.map((state) => {
                const items = filtered.filter((task) => task.status === state.name);
                return (
                  <div className="tasks-group" key={state.id}>
                    <div className="tasks-grouphead">
                      <span className="tasks-status-glyph">
                        <StatusIcon state={state} size={15} />
                      </span>
                      <strong>{state.name}</strong>
                      <span className="tasks-head-spacer" />
                      <button
                        type="button"
                        className="tasks-add-inline"
                        title={`Add task to ${state.name}`}
                        aria-label={`Add task to ${state.name}`}
                        onClick={() => setDialog({ type: "new", status: state.name })}
                      >
                        <Plus style={{ width: 14, height: 14 }} />
                      </button>
                    </div>
                    {items.map((task) => {
                      const pr = priorityGlyph(task.priority);
                      const linked = taskLinkedSessions(task.id, sessions);
                      const overdue = isDueOverdue(task.dueDate, state.isClosed);
                      return (
                        <button
                          type="button"
                          key={task.id}
                          className={`tasks-row${selectedId === task.id ? " selected" : ""}`}
                          onClick={() => {
                            setSessionError("");
                            setSelectedId(task.id);
                          }}
                        >
                          <span className="tasks-status-glyph">
                            <StatusIcon state={state} size={15} />
                          </span>
                          <span className="tasks-row-id">{task.id}</span>
                          <span className="tasks-row-title">
                            <span className="tasks-row-title-text">{task.title}</span>
                            {task.label && <span className="tasks-tag">{task.label}</span>}
                            {task.blocked && <span className="tasks-tag overdue">Blocked</span>}
                            {linked.length > 0 && (
                              <span className="tasks-linked-glyph" title="Linked agent sessions">
                                ›_
                              </span>
                            )}
                            <span className="tasks-row-project">
                              {projectsById.get(task.projectId)?.name ?? task.projectId}
                            </span>
                          </span>
                          <span className="tasks-priority" style={{ color: pr.color }}>
                            {pr.glyph} {task.priority}
                          </span>
                          <span className={`tasks-due${overdue ? " overdue" : ""}`}>
                            {formatDueDate(task.dueDate)}
                          </span>
                          <span className="tasks-avatar" title={task.assignee}>
                            {assigneeInitials(task.assignee)}
                          </span>
                        </button>
                      );
                    })}
                  </div>
                );
              })}
              {!filtered.length && tasks.length > 0 && (
                <div className="tasks-empty">No matching tasks. Try changing your filters.</div>
              )}
            </>
          )}
        </div>

        {selectedTask && (
          <TaskDetailSheet
            task={selectedTask}
            project={projectsById.get(selectedTask.projectId)}
            states={states}
            assignees={assignees}
            linkedSessions={taskLinkedSessions(selectedTask.id, sessions)}
            hasArchivedSessions={sessions.some(
              (item) => item.linkedTaskId === selectedTask.id && item.archived,
            )}
            expanded={expanded}
            canPrev={selectedIndex > 0}
            canNext={selectedIndex >= 0 && selectedIndex < orderedIds.length - 1}
            sessionError={sessionError}
            onPrev={() => {
              const id = orderedIds[selectedIndex - 1];
              if (id) {
                setSessionError("");
                setSelectedId(id);
              }
            }}
            onNext={() => {
              const id = orderedIds[selectedIndex + 1];
              if (id) {
                setSessionError("");
                setSelectedId(id);
              }
            }}
            onToggleExpand={() => setExpanded((value) => !value)}
            onClose={() => {
              setSelectedId(null);
              setSessionError("");
            }}
            onUpdate={(patch) => updateTask(selectedTask.id, patch)}
            onAddCheck={async (text) => {
              try {
                replaceTask(await ade.addTaskCheck(selectedTask.id, text));
              } catch (cause) {
                onReport(errorMessage(cause));
              }
            }}
            onToggleCheck={async (checkId, done) => {
              try {
                replaceTask(await ade.updateTaskCheck(selectedTask.id, checkId, { done }));
              } catch (cause) {
                onReport(errorMessage(cause));
              }
            }}
            onDeleteCheck={async (checkId) => {
              try {
                replaceTask(await ade.deleteTaskCheck(selectedTask.id, checkId));
              } catch (cause) {
                onReport(errorMessage(cause));
              }
            }}
            onAddNote={async (text) => {
              try {
                replaceTask(await ade.addTaskNote(selectedTask.id, text));
              } catch (cause) {
                onReport(errorMessage(cause));
              }
            }}
            onDelete={() => setDialog({ type: "delete", task: selectedTask })}
            onContinueLast={(session) =>
              void (isLive(session)
                ? openExistingSession(session)
                : resumeExistingSession(session, selectedTask.id))
            }
            onStartNew={() => {
              setSessionError("");
              setDialog({ type: "start", taskId: selectedTask.id });
            }}
            onLinkExisting={() => setDialog({ type: "link", taskId: selectedTask.id })}
            onOpenSession={(session) => void openExistingSession(session)}
            onResumeSession={(session) => void resumeExistingSession(session, selectedTask.id)}
            onManageSession={(session) => setDialog({ type: "session", session })}
            onShowHistory={() => setDialog({ type: "history", taskId: selectedTask.id })}
          />
        )}
      </div>

      <footer className="tasks-bottom-bar">
        <span>Tasks workspace</span>
        <span>Local workspace · ⌘ F Search</span>
      </footer>

      {dialog?.type === "new" && (
        <NewTaskDialog
          projects={activeProjects}
          states={states}
          defaultProjectId={
            projectFilter !== "all"
              ? projectFilter
              : (activeProjectId ?? activeProjects[0]?.id ?? "")
          }
          defaultStatus={dialog.status}
          assignees={assignees}
          onCreate={async (input) => {
            const created = await ade.createTask(input);
            replaceTask(created);
            setSelectedId(created.id);
          }}
          onClose={() => setDialog(null)}
        />
      )}

      {dialog?.type === "start" && dialogTask && (
        <StartAgentDialog
          task={dialogTask}
          project={projectsById.get(dialogTask.projectId) ?? activeProjects[0]!}
          branch={
            sessions.find((s) => s.projectId === dialogTask.projectId && s.branch)?.branch ?? "main"
          }
          hasExistingSessions={taskLinkedSessions(dialogTask.id, sessions, true).length > 0}
          hasConcurrentAgent={sessions.some(
            (item) =>
              !item.archived &&
              item.projectId === dialogTask.projectId &&
              item.cwd === projectsById.get(dialogTask.projectId)?.repoPath &&
              isTaskAgentSession(item) &&
              isLive(item),
          )}
          providers={providers}
          onStart={(input) => handleStartSession(dialogTask, input)}
          onClose={() => setDialog(null)}
        />
      )}

      {dialog?.type === "link" && dialogTask && (
        <LinkSessionDialog
          task={dialogTask}
          projectName={projectsById.get(dialogTask.projectId)?.name ?? dialogTask.projectId}
          sessions={sessions}
          onLink={async (sessionId) => {
            const result = await ade.linkTaskSession(dialogTask.id, sessionId);
            replaceTask(result.task);
            await onRefreshWorkspace();
          }}
          onClose={() => setDialog(null)}
        />
      )}

      {dialog?.type === "session" && (
        <SessionActionsDialog
          session={dialog.session}
          linked={Boolean(dialog.session.linkedTaskId)}
          onRename={async (title) => {
            await ade.patchSession(dialog.session.id, { title });
            await onRefreshWorkspace();
          }}
          onStop={async () => {
            await ade.stopSession(dialog.session.id);
            await onRefreshWorkspace();
          }}
          onUnlink={async () => {
            if (!dialog.session.linkedTaskId) return;
            const result = await ade.unlinkTaskSession(
              dialog.session.linkedTaskId,
              dialog.session.id,
            );
            replaceTask(result.task);
            await onRefreshWorkspace();
          }}
          onArchive={async (archived) => {
            await ade.archiveSession(dialog.session.id, archived);
            await onRefreshWorkspace();
          }}
          onClose={() => setDialog(null)}
        />
      )}

      {dialog?.type === "resume" && (
        <ResumeRecoveryDialog
          session={dialog.session}
          needsId={dialog.needsId}
          concurrent={dialog.concurrent}
          initialError={dialog.initialError}
          onResume={(options) => resumeExistingSession(dialog.session, dialog.taskId, options)}
          {...(dialog.taskId
            ? {
                onStartNew: () => setDialog({ type: "start", taskId: dialog.taskId! }),
              }
            : {})}
          onClose={() => setDialog(null)}
        />
      )}

      {dialog?.type === "history" && (
        <SessionHistoryDialog
          {...(dialog.taskId ? { taskId: dialog.taskId } : {})}
          sessions={sessions}
          onOpen={(session) => void openExistingSession(session)}
          onResume={(session) => void resumeExistingSession(session, dialog.taskId)}
          onRestore={async (session) => {
            try {
              await ade.archiveSession(session.id, false);
              await onRefreshWorkspace();
            } catch (cause) {
              onReport(errorMessage(cause));
            }
          }}
          onManage={(session) => setDialog({ type: "session", session })}
          onClose={() => setDialog(null)}
        />
      )}

      {dialog?.type === "delete" && (
        <Modal
          title={`Delete ${dialog.task.id}`}
          description="Linked Agent Sessions will be unlinked and preserved in your workspace history."
          onClose={() => setDialog(null)}
        >
          <div className="form-actions">
            <button type="button" className="tasks-outline-btn" onClick={() => setDialog(null)}>
              Cancel
            </button>
            <button
              type="button"
              className="tasks-primary-btn"
              style={{ background: "var(--color-danger)" }}
              onClick={() => {
                const id = dialog.task.id;
                void ade
                  .deleteTask(id)
                  .then(async () => {
                    setTasks((current) => current.filter((item) => item.id !== id));
                    setSelectedId((current) => (current === id ? null : current));
                    setDialog(null);
                    await onRefreshWorkspace();
                  })
                  .catch((cause: unknown) => onReport(errorMessage(cause)));
              }}
            >
              Delete task
            </button>
          </div>
        </Modal>
      )}
    </main>
  );
}
