import type { LocalProject, LocalSession } from "@orbit/contracts/ade";
import { isTaskAgentSession, type LocalTask, type WorkflowState } from "@orbit/contracts/tasks";

export type TaskFilterState = {
  state: "Any" | "Open" | "Closed";
  assignee: string;
  label: string;
  priority: string;
  status: string;
  blocked: boolean;
  linked: boolean;
};

export const emptyTaskFilters: TaskFilterState = {
  state: "Any",
  assignee: "Any",
  label: "Any",
  priority: "Any",
  status: "Any",
  blocked: false,
  linked: false,
};

const tokenPattern = /(state|assignee|label|priority|status|is):(?:"([^"]*)"|([^\s]+))/gi;

export function parseTaskQuery(raw: string): {
  readonly text: string;
  readonly tokens: Partial<Record<"state" | "assignee" | "label" | "priority" | "status", string>>;
  readonly flags: ReadonlySet<string>;
} {
  const tokens: Partial<Record<"state" | "assignee" | "label" | "priority" | "status", string>> =
    {};
  const flags = new Set<string>();
  const text = raw
    .replace(tokenPattern, (_, rawKey: string, quoted?: string, bare?: string) => {
      const key = rawKey.toLowerCase();
      const value = (quoted ?? bare ?? "").toLowerCase();
      if (key === "is") flags.add(value);
      else if (
        key === "state" ||
        key === "assignee" ||
        key === "label" ||
        key === "priority" ||
        key === "status"
      ) {
        tokens[key] = value;
      }
      return "";
    })
    .trim()
    .toLowerCase();
  return { text, tokens, flags };
}

export function buildTaskQuery(currentRaw: string, filters: TaskFilterState): string {
  const freeText = currentRaw.replace(tokenPattern, "").trim();
  const parts: string[] = [];
  if (freeText) parts.push(freeText);
  const format = (key: string, value: string) =>
    `${key}:${value.includes(" ") ? `"${value}"` : value.toLowerCase()}`;
  if (filters.state !== "Any") parts.push(format("state", filters.state));
  if (filters.assignee !== "Any") parts.push(format("assignee", filters.assignee));
  if (filters.label !== "Any") parts.push(format("label", filters.label));
  if (filters.priority !== "Any") parts.push(format("priority", filters.priority));
  if (filters.status !== "Any") parts.push(format("status", filters.status));
  if (filters.blocked) parts.push("is:blocked");
  if (filters.linked) parts.push("is:linked");
  return parts.join(" ");
}

export function hasActiveTaskFilters(filters: TaskFilterState, rawQuery: string): boolean {
  return (
    rawQuery.trim().length > 0 ||
    filters.state !== "Any" ||
    filters.assignee !== "Any" ||
    filters.label !== "Any" ||
    filters.priority !== "Any" ||
    filters.status !== "Any" ||
    filters.blocked ||
    filters.linked
  );
}

export function filterTasks(
  tasks: ReadonlyArray<LocalTask>,
  rawQuery: string,
  projectId: string,
  projectsById: ReadonlyMap<string, LocalProject>,
  sessions: ReadonlyArray<LocalSession>,
  states: ReadonlyArray<WorkflowState>,
): ReadonlyArray<LocalTask> {
  const { text, tokens, flags } = parseTaskQuery(rawQuery);
  const closedStates = new Set(
    states.filter((state) => state.isClosed).map((state) => state.name.toLowerCase()),
  );
  const linkedTaskIds = new Set(
    sessions
      .filter((session) => !session.archived && session.linkedTaskId && isTaskAgentSession(session))
      .map((session) => session.linkedTaskId as string),
  );
  return tasks.filter((task) => {
    if (projectId !== "all" && task.projectId !== projectId) return false;
    const projectName = projectsById.get(task.projectId)?.name ?? "";
    if (
      text &&
      !`${task.id} ${task.title} ${projectName} ${task.label}`.toLowerCase().includes(text)
    ) {
      return false;
    }
    const isClosed = closedStates.has(task.status.toLowerCase());
    if (tokens.state === "open" && isClosed) return false;
    if (tokens.state === "closed" && !isClosed) return false;
    if (tokens.assignee && task.assignee.toLowerCase() !== tokens.assignee) return false;
    if (tokens.label) {
      const normalized = task.label.trim() ? task.label.toLowerCase() : "none";
      if (normalized !== tokens.label) return false;
    }
    if (tokens.priority && task.priority.toLowerCase() !== tokens.priority) return false;
    if (tokens.status && task.status.toLowerCase() !== tokens.status) return false;
    if (flags.has("blocked") && !task.blocked) return false;
    if (flags.has("linked") && !linkedTaskIds.has(task.id)) return false;
    return true;
  });
}

export function taskLinkedSessions(
  taskId: string,
  sessions: ReadonlyArray<LocalSession>,
  includeArchived = false,
): ReadonlyArray<LocalSession> {
  return sessions
    .filter(
      (session) =>
        session.linkedTaskId === taskId &&
        isTaskAgentSession(session) &&
        (includeArchived || !session.archived),
    )
    .sort((a, b) => {
      const ta = Date.parse(a.lastUsedAt ?? a.updatedAt) || 0;
      const tb = Date.parse(b.lastUsedAt ?? b.updatedAt) || 0;
      return tb - ta;
    });
}

export function isDueOverdue(dueDate: string, isClosed: boolean, now = new Date()): boolean {
  const clean = dueDate.trim();
  if (!clean || clean === "—" || isClosed) return false;
  // V8 parses month-day strings without a year (e.g. "Dec 23") as year 2001.
  const withYear = /^[A-Za-z]{3,9}\s+\d{1,2}$/.test(clean)
    ? `${clean}, ${now.getFullYear()}`
    : clean;
  const parsed = Date.parse(withYear);
  if (!Number.isFinite(parsed)) return false;
  const today = new Date(now);
  today.setHours(0, 0, 0, 0);
  return parsed < today.getTime();
}

export function formatDueDate(dueDate: string): string {
  if (!dueDate.trim()) return "—";
  return dueDate;
}

export function assigneeInitials(name: string): string {
  const clean = name.trim();
  if (!clean || clean === "Unassigned") return "—";
  const parts = clean.split(/\s+/).filter(Boolean);
  if (parts.length >= 2) return ((parts[0]?.[0] ?? "") + (parts[1]?.[0] ?? "")).toUpperCase();
  return clean.slice(0, 2).toUpperCase();
}
