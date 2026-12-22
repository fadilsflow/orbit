import { Popover } from "@base-ui/react/popover";
import { ProjectMark } from "./project-appearance.tsx";
import { WorkspaceIcon } from "./workspace-icons.tsx";
import type { GitStatus, LocalProject, LocalSession, Worktree } from "@orbit/contracts/ade";
import type { TerminalPreset } from "@orbit/contracts/domain";
import {
  Archive,
  ArrowDown,
  ArrowUp,
  ChevronDown,
  ChevronRight,
  GitBranch,
  GitFork,
  Link2,
  ListFilter,
  Moon,
  Pin,
  RotateCcw,
} from "lucide-react";
import { useState } from "react";
import type { KeyboardEvent } from "react";
import {
  formText,
  IconButton,
  isLive,
  PresetIcon,
  sessionPreset,
  presetName,
  RowMenu,
  activeAgentActivity,
  AgentActivityIndicator,
  SessionStatus,
  type ActionItem,
} from "./chrome.tsx";

type Props = {
  projects: ReadonlyArray<LocalProject>;
  sessions: ReadonlyArray<LocalSession>;
  git: Readonly<Record<string, GitStatus>>;
  activeProject: string | null;
  activeSession: string | null;
  activeWorktree: string | null;
  busy: boolean;
  gitOpen: boolean;
  onGit: () => void;
  onCommands: () => void;
  onProject: (id: string) => void;
  onSession: (session: LocalSession) => void;
  onWorktree: (project: LocalProject, tree: Worktree) => void;
  onAdd: () => void;
  onSettings: () => void;
  onNew: (project: LocalProject) => void;
  onCloseExited: () => void;
  projectMenu: (value: LocalProject) => ReadonlyArray<ActionItem>;
  worktreeMenu: (value: LocalProject, tree: Worktree) => ReadonlyArray<ActionItem>;
  sessionMenu: (value: LocalSession) => ReadonlyArray<ActionItem>;
  onRenameSession: (session: LocalSession, title: string) => Promise<void>;
  onError: (message: string) => void;
};

function navigate(event: KeyboardEvent<HTMLElement>) {
  const target = event.target;
  if (!(target instanceof HTMLElement) || !target.matches("[data-nav]")) return;
  if (!["ArrowDown", "ArrowUp", "Home", "End"].includes(event.key)) return;
  const rows = [...event.currentTarget.querySelectorAll<HTMLButtonElement>("[data-nav]")];
  const index = rows.indexOf(target as HTMLButtonElement);
  if (index < 0) return;
  event.preventDefault();
  const next =
    event.key === "Home"
      ? 0
      : event.key === "End"
        ? rows.length - 1
        : (index + (event.key === "ArrowDown" ? 1 : -1) + rows.length) % rows.length;
  rows[next]?.focus();
}

export function Sidebar(props: Props) {
  const [status, setStatus] = useState<"all" | "active" | "exited">("all");
  const [preset, setPreset] = useState<TerminalPreset | "all">("all");
  const [pinnedOnly, setPinnedOnly] = useState(false);
  const [folded, setFolded] = useState<ReadonlySet<string>>(() => new Set());
  const [archived, setArchived] = useState(false);
  const [editing, setEditing] = useState<string | null>(null);
  const filterSession = (item: LocalSession) =>
    (status === "exited" ? true : !item.archived) &&
    (preset === "all" || sessionPreset(item) === preset) &&
    (status === "all" || (status === "active") === isLive(item)) &&
    (!pinnedOnly || item.pinned);
  const toggle = (id: string) =>
    setFolded((old) => {
      const next = new Set(old);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  const hasFilters = status !== "all" || preset !== "all" || pinnedOnly || archived;
  const resetFilters = () => {
    setStatus("all");
    setPreset("all");
    setPinnedOnly(false);
    setArchived(false);
  };
  const renderSession = (session: LocalSession) => {
    const items: ReadonlyArray<ActionItem> = [
      { label: "Rename inline", run: () => setEditing(session.id) },
      ...props.sessionMenu(session),
    ];
    return (
      <RowMenu
        label={`Session actions for ${session.title}`}
        key={session.id}
        items={items}
        contextOnly
      >
        <div className="session-row" data-current={session.id === props.activeSession}>
          {editing === session.id ? (
            <form
              className="inline-rename"
              onSubmit={(event) => {
                event.preventDefault();
                const name = formText(new FormData(event.currentTarget), "name");
                void props.onRenameSession(session, name).then(
                  () => setEditing(null),
                  (cause: unknown) => props.onError(String(cause)),
                );
              }}
            >
              <PresetIcon preset={sessionPreset(session)} />
              <input
                name="name"
                autoFocus
                aria-label="Session name"
                defaultValue={session.title}
                required
                maxLength={100}
                onKeyDown={(event) => {
                  if (event.key === "Escape") setEditing(null);
                }}
              />
            </form>
          ) : (
            <button
              type="button"
              className="tree-button"
              data-nav
              aria-current={session.id === props.activeSession || undefined}
              title={[
                session.title,
                presetName[sessionPreset(session)],
                session.branch,
                session.error ??
                  (session.exitCode === null ? session.status : "Exit " + session.exitCode),
                "Last activity " + new Date(session.updatedAt).toLocaleString(),
              ]
                .filter(Boolean)
                .join(" · ")}
              onClick={() => props.onSession(session)}
              onKeyDown={(event) => {
                if (event.key === "F2") {
                  event.preventDefault();
                  setEditing(session.id);
                }
              }}
            >
              <PresetIcon preset={sessionPreset(session)} />
              <span>{session.title}</span>
              {session.detectedAgent && session.detectedAgent !== session.preset && (
                <span className="row-tag">{presetName[session.detectedAgent]}</span>
              )}
              {session.pinned && <Pin className="pin" />}
              {session.archived && <span className="row-tag">archived</span>}
              {session.linkedTaskId && (
                <Link2 className="task-link" aria-label={`Task ${session.linkedTaskId}`} />
              )}
              {session.exitCode !== null && <span className="exit-code">{session.exitCode}</span>}
              <SessionStatus session={session} />
            </button>
          )}
        </div>
      </RowMenu>
    );
  };
  const renderProject = (item: LocalProject) => {
    const repository = props.git[item.id];
    const branch = repository?.branch;
    const projectSessions = props.sessions.filter((session) => session.projectId === item.id);
    const sessions = projectSessions.filter(filterSession);
    const activity = activeAgentActivity(projectSessions);
    const trees = (repository?.worktrees ?? []).filter((tree) => tree.path !== item.repoPath);
    if ((status !== "all" || preset !== "all") && !sessions.length && !item.archived) return null;
    if (pinnedOnly && !item.pinned && !sessions.length) return null;
    const active = props.activeProject === item.id;
    const open = !item.archived && !folded.has(item.id);
    return (
      <div className="project-group" key={item.id}>
        <RowMenu label={`Project actions for ${item.name}`} items={props.projectMenu(item)}>
          <div className="project-row" data-current={active && !props.activeWorktree}>
            {!item.archived && (
              <IconButton
                label={open ? "Collapse " + item.name : "Expand " + item.name}
                onClick={() => toggle(item.id)}
              >
                {open ? <ChevronDown /> : <ChevronRight />}
              </IconButton>
            )}
            <button
              type="button"
              className="tree-button"
              data-nav
              disabled={item.archived}
              title={branch ? `${item.repoPath} · ${branch}` : item.repoPath}
              onClick={() => props.onProject(item.id)}
              onKeyDown={(event) => {
                if (event.key === "ArrowLeft" && open) toggle(item.id);
                if (event.key === "ArrowRight" && !open) toggle(item.id);
              }}
            >
              <ProjectMark project={item} />
              <strong>{item.name}</strong>
              {activity && <AgentActivityIndicator activity={activity} />}
              {item.pinned && <Pin className="pin" />}
              {Boolean(repository?.files.length) && (
                <span className="dirty-dot" title="Working tree has changes" />
              )}
            </button>
            {!item.archived && (
              <IconButton label={`New shell in ${item.name}`} onClick={() => props.onNew(item)}>
                <WorkspaceIcon name="plus" />
              </IconButton>
            )}
          </div>
        </RowMenu>
        {open && (
          <div className="project-children">
            {sessions
              .filter((session) => !trees.some((tree) => tree.path === session.worktreePath))
              .map(renderSession)}
            {trees.map((tree) => {
              const activity = activeAgentActivity(
                projectSessions.filter((session) => session.worktreePath === tree.path),
              );
              return (
                <div className="worktree-group" key={tree.path}>
                  <RowMenu
                    label={`Worktree actions for ${tree.branch ?? tree.path}`}
                    items={props.worktreeMenu(item, tree)}
                  >
                    <div
                      className="worktree-row"
                      data-current={active && tree.path === props.activeWorktree}
                    >
                      <button
                        type="button"
                        className="tree-button"
                        data-nav
                        title={tree.path}
                        onClick={() => props.onWorktree(item, tree)}
                      >
                        <GitFork />
                        <span>{tree.branch ?? tree.path.split(/[/\\]/).at(-1)}</span>
                        {activity && <AgentActivityIndicator activity={activity} />}
                        {tree.locked && <span className="row-tag">locked</span>}
                      </button>
                    </div>
                  </RowMenu>
                  {sessions
                    .filter((session) => session.worktreePath === tree.path)
                    .map(renderSession)}
                </div>
              );
            })}
          </div>
        )}
      </div>
    );
  };
  const visible = props.projects
    .filter((project) => !project.archived)
    .map(renderProject)
    .filter(Boolean);
  const hidden = props.projects.filter((project) => project.archived);
  const exited = props.sessions.filter((item) => !isLive(item)).length;
  return (
    <section className="sidebar" aria-label="Projects sidebar" onKeyDown={navigate}>
      <div className="tree-legend">
        <h2>{status === "exited" ? "Session history" : "Projects"}</h2>
        <div className="tree-actions">
          <Popover.Root>
            <Popover.Trigger
              className="icon-button filter-trigger"
              aria-label="Session filters"
              title="Session filters"
              data-active={hasFilters || undefined}
            >
              <ListFilter />
              {hasFilters && <span className="filter-dot" aria-hidden="true" />}
            </Popover.Trigger>
            <Popover.Portal>
              <Popover.Positioner
                side="bottom"
                align="end"
                sideOffset={6}
                className="overlay-layer"
              >
                <Popover.Popup className="filter-popover" aria-label="Sidebar filters">
                  <div className="filter-section">
                    <span className="filter-label">Status</span>
                    <div className="filter-segmented" role="group" aria-label="Session status">
                      {(
                        [
                          ["all", "All"],
                          ["active", "Active"],
                          ["exited", "Exited"],
                        ] as const
                      ).map(([value, label]) => (
                        <button
                          key={value}
                          type="button"
                          aria-pressed={status === value}
                          onClick={() => setStatus(value)}
                        >
                          {label}
                        </button>
                      ))}
                    </div>
                  </div>
                  <div className="filter-section">
                    <span className="filter-label">Preset</span>
                    <div className="filter-chips" role="group" aria-label="Session preset">
                      <button
                        type="button"
                        aria-pressed={preset === "all"}
                        onClick={() => setPreset("all")}
                      >
                        All
                      </button>
                      {Object.entries(presetName).map(([id, name]) => (
                        <button
                          key={id}
                          type="button"
                          aria-pressed={preset === id}
                          onClick={() => setPreset(id as TerminalPreset)}
                        >
                          {name}
                        </button>
                      ))}
                    </div>
                  </div>
                  <div className="filter-section">
                    <span className="filter-label">Filters</span>
                    <button
                      type="button"
                      className="filter-toggle"
                      role="switch"
                      aria-checked={status === "active"}
                      onClick={() => setStatus(status === "active" ? "all" : "active")}
                    >
                      <Moon />
                      <span>Hide exited sessions</span>
                      <span className="toggle-track" aria-hidden="true">
                        <span className="toggle-thumb" />
                      </span>
                    </button>
                    <button
                      type="button"
                      className="filter-toggle"
                      role="switch"
                      aria-checked={pinnedOnly}
                      onClick={() => setPinnedOnly((value) => !value)}
                    >
                      <Pin />
                      <span>Pinned only</span>
                      <span className="toggle-track" aria-hidden="true">
                        <span className="toggle-thumb" />
                      </span>
                    </button>
                    {!!hidden.length && (
                      <button
                        type="button"
                        className="filter-toggle"
                        role="switch"
                        aria-checked={archived}
                        onClick={() => setArchived((value) => !value)}
                      >
                        <Archive />
                        <span>Show archived projects</span>
                        <span className="toggle-track" aria-hidden="true">
                          <span className="toggle-thumb" />
                        </span>
                      </button>
                    )}
                  </div>
                  {hasFilters && (
                    <div className="filter-footer">
                      <button type="button" className="filter-reset" onClick={resetFilters}>
                        <RotateCcw /> Reset filters
                      </button>
                    </div>
                  )}
                </Popover.Popup>
              </Popover.Positioner>
            </Popover.Portal>
          </Popover.Root>
          <IconButton label="Add project" onClick={props.onAdd}>
            <WorkspaceIcon name="plus" />
          </IconButton>
        </div>
      </div>
      <div className="sidebar-scroll">
        {visible}
        {!visible.length && (
          <p className="sidebar-empty">
            {props.busy
              ? "Loading workspace…"
              : hasFilters
                ? "No matching projects or sessions."
                : "Add a folder to start a workspace."}
          </p>
        )}
        {!!hidden.length && (
          <div className="archived-section">
            <button type="button" onClick={() => setArchived(!archived)} aria-expanded={archived}>
              {archived ? <ChevronDown /> : <ChevronRight />}
              <Archive /> Archived <span>{hidden.length}</span>
            </button>
            {archived && hidden.map(renderProject)}
          </div>
        )}
      </div>
      <div className="sidebar-footer">
        <div className="sidebar-history">
          <button
            type="button"
            aria-pressed={status === "exited"}
            onClick={() => {
              setStatus(status === "exited" ? "all" : "exited");
              setPreset("all");
              if (status !== "exited") setFolded(new Set());
            }}
          >
            <WorkspaceIcon name="history" /> Session history <span>{exited}</span>
          </button>
          {status === "exited" && exited > 0 && (
            <IconButton label="Close exited sessions" onClick={props.onCloseExited}>
              <WorkspaceIcon name="close" />
            </IconButton>
          )}
        </div>
        <div className="sidebar-utilities">
          <button type="button" onClick={props.onSettings}>
            <WorkspaceIcon name="settings" /> Settings
          </button>
          <IconButton label="Quick commands" onClick={props.onCommands}>
            <WorkspaceIcon name="code" />
          </IconButton>
          <IconButton label="Toggle source control" pressed={props.gitOpen} onClick={props.onGit}>
            <WorkspaceIcon name="git" />
          </IconButton>
        </div>
      </div>
    </section>
  );
}

export const moveItems = (run: (step: -1 | 1) => void): ActionItem[] => [
  { label: "Move up", icon: <ArrowUp />, run: () => run(-1) },
  { label: "Move down", icon: <ArrowDown />, run: () => run(1) },
];

export function BranchTag({ branch }: { branch: string }) {
  return (
    <span className="branch-tag" title={branch}>
      <GitBranch />
      {branch}
    </span>
  );
}
