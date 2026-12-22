import type { LocalProject, LocalSession } from "@orbit/contracts/ade";
import { defaultWorkflowStates, type LocalTask } from "@orbit/contracts/tasks";
import { describe, expect, it } from "vite-plus/test";
import {
  assigneeInitials,
  buildTaskQuery,
  emptyTaskFilters,
  filterTasks,
  isDueOverdue,
  parseTaskQuery,
} from "./task-query.ts";

const project: LocalProject = {
  id: "p1",
  name: "orbit",
  repoPath: "/repo/orbit",
  createdAt: "2026-12-22T00:00:00Z",
  pinned: false,
  archived: false,
  position: 0,
};

const states = defaultWorkflowStates.map((s) => ({ ...s, createdAt: "2026-12-22T00:00:00Z" }));

const sampleTasks: ReadonlyArray<LocalTask> = [
  {
    id: "ORB-1",
    projectId: "p1",
    title: "Design task workspace",
    description: "",
    status: "In progress",
    priority: "High",
    assignee: "Fadil",
    label: "enhancement",
    dueDate: "",
    blocked: false,
    blockReason: "",
    nextAction: "",
    position: 0,
    checks: [],
    notes: [],
    activity: [],
    createdAt: "2026-12-22T00:00:00Z",
    updatedAt: "2026-12-22T00:00:00Z",
  },
  {
    id: "ORB-2",
    projectId: "p1",
    title: "Handle reconnect edge cases",
    description: "",
    status: "Done",
    priority: "Urgent",
    assignee: "Aldi",
    label: "bug",
    dueDate: "2020-01-01",
    blocked: true,
    blockReason: "Needs trace",
    nextAction: "",
    position: 1,
    checks: [],
    notes: [],
    activity: [],
    createdAt: "2026-12-22T00:00:00Z",
    updatedAt: "2026-12-22T00:00:00Z",
  },
];

const sessions: ReadonlyArray<LocalSession> = [
  {
    id: "a1",
    projectId: "p1",
    title: "Codex",
    preset: "codex",
    command: null,
    cwd: "/repo/orbit",
    worktreePath: null,
    branch: "main",
    status: "running",
    exitCode: null,
    linkedTaskId: "ORB-1",
    isAgentSession: true,
    archived: false,
    createdAt: "2026-12-22T00:00:00Z",
    updatedAt: "2026-12-22T00:00:00Z",
    pinned: false,
    position: 0,
    notes: "",
    nextAction: "",
    error: null,
    revision: 0,
  },
];

describe("task-query helpers", () => {
  it("parses and rebuilds bidirectional filter tokens", () => {
    const query = buildTaskQuery("reconnect", {
      ...emptyTaskFilters,
      state: "Open",
      status: "In progress",
      blocked: true,
      linked: true,
    });
    expect(query).toBe('reconnect state:open status:"In progress" is:blocked is:linked');
    const parsed = parseTaskQuery(query);
    expect(parsed.text).toBe("reconnect");
    expect(parsed.tokens).toEqual({ state: "open", status: "in progress" });
    expect(parsed.flags.has("blocked")).toBe(true);
    expect(parsed.flags.has("linked")).toBe(true);
  });

  it("filters by state, assignee, blocked, and linked agent sessions", () => {
    const map = new Map([[project.id, project]]);
    expect(
      filterTasks(sampleTasks, "state:open", "all", map, sessions, states).map((t) => t.id),
    ).toEqual(["ORB-1"]);
    expect(
      filterTasks(sampleTasks, "is:linked", "all", map, sessions, states).map((t) => t.id),
    ).toEqual(["ORB-1"]);
    expect(
      filterTasks(sampleTasks, "is:blocked", "all", map, sessions, states).map((t) => t.id),
    ).toEqual(["ORB-2"]);
  });

  it("computes overdue state and assignee initials", () => {
    const dec22 = new Date(2026, 11, 22, 12, 0, 0);
    expect(isDueOverdue("2020-01-01", false, dec22)).toBe(true);
    expect(isDueOverdue("2020-01-01", true, dec22)).toBe(false);
    expect(isDueOverdue("Dec 21", false, dec22)).toBe(true);
    expect(isDueOverdue("Dec 23", false, dec22)).toBe(false);
    expect(isDueOverdue("Dec 20", true, dec22)).toBe(false);
    expect(assigneeInitials("Fadil")).toBe("FA");
    expect(assigneeInitials("Unassigned")).toBe("—");
  });
});
