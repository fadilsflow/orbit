import { randomUUID } from "node:crypto";
import {
  buildTaskContextPrompt,
  isTaskAgentSession,
  workflowStateIcons,
  workflowStateNamePattern,
  type CreateTaskFromSessionRequest,
  type CreateTaskRequest,
  type CreateWorkflowStateRequest,
  type StartTaskSessionRequest,
  type UpdateTaskRequest,
  type UpdateWorkflowStateRequest,
} from "@orbit/contracts/tasks";
import { presetLabels } from "@orbit/contracts/ade";
import { fail } from "./failure.ts";
import { findExecutable, launchConfig } from "./processes.ts";
import type { LocalStore } from "./storage.ts";
import type { TerminalManager } from "./terminals.ts";
import type { createWorkspace } from "./workspace.ts";

const text = (value: string, label: string, max: number, required = false) => {
  const cleaned = value.trim();
  if (required && !cleaned) return fail(`${label} is required`);
  if (cleaned.length > max) return fail(`${label} exceeds ${max} characters`);
  return cleaned;
};

export function createTaskService(
  store: LocalStore,
  workspace: ReturnType<typeof createWorkspace>,
  terminals: TerminalManager,
) {
  const getTask = (id: string) => store.getTask(id) ?? fail("Task not found", 404);
  const logActivity = (taskId: string, kind: string, message: string) => {
    store.addTaskActivity({
      id: randomUUID(),
      taskId,
      kind,
      text: message,
      createdAt: new Date().toISOString(),
    });
  };
  const validStatus = (name: string) => {
    const cleaned = name.trim();
    const state = store.listWorkflowStates().find((item) => item.name === cleaned);
    if (!state) return fail(`Unknown workflow state: ${cleaned}`);
    return state.name;
  };

  return {
    list: async (projectId?: string) => {
      if (projectId && !store.getProject(projectId)) fail("Project not found", 404);
      return {
        tasks: store.listTasks(projectId),
        states: store.listWorkflowStates(),
        providers: await workspace.providers(),
      };
    },
    get: (id: string) => getTask(id),
    create: (input: CreateTaskRequest) => {
      const project = store.getProject(input.projectId);
      if (!project) return fail("Project not found", 404);
      if (project.archived) return fail("Restore the archived project first", 409);
      const id = store.nextTaskId("ORB");
      const now = new Date().toISOString();
      const status = input.status ? validStatus(input.status) : "Todo";
      const task = {
        id,
        projectId: project.id,
        title: text(input.title, "Title", 200, true),
        description: text(input.description ?? "", "Description", 50000),
        status,
        priority: input.priority ?? "Medium",
        assignee: text(input.assignee ?? "Unassigned", "Assignee", 80) || "Unassigned",
        label: text(input.label ?? "", "Label", 60),
        dueDate: text(input.dueDate ?? "", "Due date", 40),
        blocked: false,
        blockReason: "",
        nextAction: "",
        position: Date.now(),
        createdAt: now,
        updatedAt: now,
      };
      store.upsertTask(task);
      logActivity(id, "created", `Task created in ${project.name}`);
      return getTask(id);
    },
    update: (id: string, patch: UpdateTaskRequest) => {
      const old = getTask(id);
      const now = new Date().toISOString();
      const nextStatus = patch.status === undefined ? old.status : validStatus(patch.status);
      const nextPriority = patch.priority ?? old.priority;
      const nextAssignee =
        patch.assignee === undefined
          ? old.assignee
          : text(patch.assignee, "Assignee", 80) || "Unassigned";
      const nextBlocked = patch.blocked ?? old.blocked;
      const updated = {
        id: old.id,
        projectId: old.projectId,
        title: patch.title === undefined ? old.title : text(patch.title, "Title", 200, true),
        description:
          patch.description === undefined
            ? old.description
            : text(patch.description, "Description", 50000),
        status: nextStatus,
        priority: nextPriority,
        assignee: nextAssignee,
        label: patch.label === undefined ? old.label : text(patch.label, "Label", 60),
        dueDate: patch.dueDate === undefined ? old.dueDate : text(patch.dueDate, "Due date", 40),
        blocked: nextBlocked,
        blockReason:
          patch.blockReason === undefined
            ? old.blockReason
            : text(patch.blockReason, "Blocker reason", 2000),
        nextAction:
          patch.nextAction === undefined
            ? old.nextAction
            : text(patch.nextAction, "Next action", 1000),
        position: patch.position ?? old.position,
        createdAt: old.createdAt,
        updatedAt: now,
      };
      store.upsertTask(updated);
      if (nextStatus !== old.status)
        logActivity(id, "status", `Moved from ${old.status} to ${nextStatus}`);
      if (nextPriority !== old.priority)
        logActivity(id, "priority", `Priority changed to ${nextPriority}`);
      if (nextAssignee !== old.assignee)
        logActivity(id, "assignee", `Assignee changed to ${nextAssignee}`);
      if (nextBlocked !== old.blocked)
        logActivity(id, "blocked", nextBlocked ? "Marked as blocked" : "Blocker cleared");
      return getTask(id);
    },
    remove: (id: string) => {
      getTask(id);
      store.deleteTask(id);
    },
    addState: (input: CreateWorkflowStateRequest) => {
      const name = input.name.trim();
      if (!workflowStateNamePattern.test(name)) {
        return fail("Use letters, numbers, spaces, underscores, or hyphens (1–40 characters)");
      }
      const existing = store.listWorkflowStates();
      if (existing.some((state) => state.name.toLowerCase() === name.toLowerCase())) {
        return fail(`Workflow state "${name}" already exists`, 409);
      }
      const allowedIcons = new Set<string>(workflowStateIcons);
      const rawSymbol = input.symbol?.trim() ?? "";
      const symbol = allowedIcons.has(rawSymbol) ? rawSymbol : rawSymbol.slice(0, 2) || "circle";
      const state = {
        id: "state-" + randomUUID().slice(0, 8),
        name,
        color: input.color && /^#[0-9a-f]{6}$/i.test(input.color) ? input.color : "#9d9d9d",
        symbol,
        position: existing.length,
        isDefault: false,
        isClosed: Boolean(input.isClosed),
        createdAt: new Date().toISOString(),
      };
      store.addWorkflowState(state);
      return state;
    },
    updateState: (id: string, input: UpdateWorkflowStateRequest) => {
      const existing = store.getWorkflowState(id);
      if (!existing) return fail("Workflow state not found", 404);
      const name = input.name === undefined ? existing.name : input.name.trim();
      if (!workflowStateNamePattern.test(name)) {
        return fail("Use letters, numbers, spaces, underscores, or hyphens (1–40 characters)");
      }
      const conflict = store
        .listWorkflowStates()
        .some((item) => item.id !== id && item.name.toLowerCase() === name.toLowerCase());
      if (conflict) return fail(`Workflow state "${name}" already exists`, 409);
      const color =
        input.color === undefined
          ? existing.color
          : /^#[0-9a-f]{6}$/i.test(input.color)
            ? input.color
            : existing.color;
      const allowedIcons = new Set<string>(workflowStateIcons);
      const symbol =
        input.symbol === undefined
          ? existing.symbol
          : allowedIcons.has(input.symbol.trim())
            ? input.symbol.trim()
            : existing.symbol;
      const isClosed = input.isClosed ?? existing.isClosed;
      store.updateWorkflowState(id, existing.name, { name, color, symbol, isClosed });
      return store.getWorkflowState(id) ?? { ...existing, name, color, symbol, isClosed };
    },
    reorderStates: (ids: ReadonlyArray<string>) => {
      const current = store.listWorkflowStates();
      const known = new Set(current.map((state) => state.id));
      if (
        ids.length !== current.length ||
        new Set(ids).size !== ids.length ||
        ids.some((id) => !known.has(id))
      ) {
        return fail("Provide every workflow state ID once to reorder");
      }
      store.reorderWorkflowStates(ids);
      return { states: store.listWorkflowStates() };
    },
    deleteState: (id: string) => {
      const current = store.listWorkflowStates();
      const existing = current.find((state) => state.id === id);
      if (!existing) return fail("Workflow state not found", 404);
      const remaining = current.filter((state) => state.id !== id);
      if (!remaining.length) return fail("At least one workflow state is required", 409);
      const fallback = remaining[0]!;
      const movedCount = store.deleteWorkflowState(id, existing.name, fallback.name);
      return {
        states: store.listWorkflowStates(),
        movedTo: movedCount > 0 ? fallback.name : null,
        movedCount,
      };
    },
    addCheck: (taskId: string, rawText: string) => {
      const task = getTask(taskId);
      const value = text(rawText, "Checklist item", 400, true);
      const item = {
        id: randomUUID(),
        taskId: task.id,
        text: value,
        done: false,
        position: task.checks.length,
      };
      store.upsertChecklistItem(item);
      store.upsertTask({ ...task, updatedAt: new Date().toISOString() });
      return getTask(taskId);
    },
    updateCheck: (
      taskId: string,
      checkId: string,
      patch: { readonly text?: string | undefined; readonly done?: boolean | undefined },
    ) => {
      const task = getTask(taskId);
      const existing = task.checks.find((item) => item.id === checkId);
      if (!existing) return fail("Checklist item not found", 404);
      store.upsertChecklistItem({
        ...existing,
        text:
          patch.text === undefined ? existing.text : text(patch.text, "Checklist item", 400, true),
        done: patch.done ?? existing.done,
      });
      store.upsertTask({ ...task, updatedAt: new Date().toISOString() });
      return getTask(taskId);
    },
    deleteCheck: (taskId: string, checkId: string) => {
      const task = getTask(taskId);
      store.deleteChecklistItem(task.id, checkId);
      store.upsertTask({ ...task, updatedAt: new Date().toISOString() });
      return getTask(taskId);
    },
    addNote: (taskId: string, rawText: string) => {
      const task = getTask(taskId);
      const value = text(rawText, "Note", 10000, true);
      const now = new Date().toISOString();
      store.addTaskNote({ id: randomUUID(), taskId: task.id, text: value, createdAt: now });
      logActivity(taskId, "note", value);
      store.upsertTask({ ...task, updatedAt: now });
      return getTask(taskId);
    },
    startSession: async (taskId: string, input: StartTaskSessionRequest) => {
      const task = getTask(taskId);
      const project = store.getProject(task.projectId);
      if (!project) return fail("Project not found", 404);
      if (project.archived) return fail("Restore the archived project first", 409);
      const { executable } = launchConfig(store.getPreferences(), input.provider);
      const resolved = await findExecutable(executable);
      if (!resolved) {
        return fail(
          `${presetLabels[input.provider]} CLI is not available on PATH (${executable}). Install it or configure its path in Settings.`,
          422,
        );
      }
      const includeContext = input.includeContext ?? true;
      const initialPrompt = buildTaskContextPrompt(task, {
        includeContext,
        ...(input.instructions !== undefined ? { instructions: input.instructions } : {}),
      });
      const concurrent = store
        .listSessions()
        .some(
          (item) =>
            !item.archived &&
            item.cwd === project.repoPath &&
            isTaskAgentSession(item) &&
            terminals.busy(item.id),
        );
      const session = await workspace.createSession({
        projectId: project.id,
        preset: input.provider,
        title: (input.title?.trim() || task.title).slice(0, 100),
        linkedTaskId: task.id,
        ...(initialPrompt ? { initialPrompt } : {}),
        ...(input.cols !== undefined ? { cols: input.cols } : {}),
        ...(input.rows !== undefined ? { rows: input.rows } : {}),
      });
      if (input.moveToInProgress && task.status !== "Done" && task.status !== "In progress") {
        const hasInProgress = store
          .listWorkflowStates()
          .some((state) => state.name === "In progress");
        if (hasInProgress) {
          store.upsertTask({
            id: task.id,
            projectId: task.projectId,
            title: task.title,
            description: task.description,
            status: "In progress",
            priority: task.priority,
            assignee: task.assignee,
            label: task.label,
            dueDate: task.dueDate,
            blocked: task.blocked,
            blockReason: task.blockReason,
            nextAction: task.nextAction,
            position: task.position,
            createdAt: task.createdAt,
            updatedAt: new Date().toISOString(),
          });
          logActivity(task.id, "status", `Moved from ${task.status} to In progress`);
        }
      }
      logActivity(
        task.id,
        "session_started",
        `Started ${presetLabels[input.provider]} session "${session.title}"`,
      );
      return {
        task: getTask(task.id),
        session,
        concurrentWarning: concurrent,
      };
    },
    linkSession: (taskId: string, sessionId: string) => {
      const task = getTask(taskId);
      const session = store.getSession(sessionId);
      if (!session) return fail("Agent session not found", 404);
      if (session.projectId !== task.projectId) {
        return fail("Session belongs to a different project", 403);
      }
      if (session.archived) return fail("Restore the archived session before linking", 409);
      const detected = terminals.agent(session.id);
      if (!isTaskAgentSession({ ...session, detectedAgent: detected })) {
        return fail(
          "Only Agent Sessions can be linked to a task, not generic shell terminals",
          400,
        );
      }
      const now = new Date().toISOString();
      store.upsertSession({
        ...session,
        isAgentSession: true,
        linkedTaskId: task.id,
        updatedAt: now,
      });
      logActivity(task.id, "session_linked", `Linked agent session "${session.title}"`);
      return { task: getTask(task.id), session: store.getSession(session.id)! };
    },
    unlinkSession: (taskId: string, sessionId: string) => {
      const task = getTask(taskId);
      const session = store.getSession(sessionId);
      if (!session) return fail("Agent session not found", 404);
      if (session.linkedTaskId !== task.id) return { task: getTask(task.id), session };
      store.upsertSession({ ...session, linkedTaskId: null, updatedAt: new Date().toISOString() });
      logActivity(task.id, "session_unlinked", `Unlinked agent session "${session.title}"`);
      return { task: getTask(task.id), session: store.getSession(session.id)! };
    },
    createTaskFromSession: (sessionId: string, input: CreateTaskFromSessionRequest) => {
      const session = store.getSession(sessionId);
      if (!session) return fail("Agent session not found", 404);
      const detected = terminals.agent(session.id);
      if (!isTaskAgentSession({ ...session, detectedAgent: detected })) {
        return fail("Only Agent Sessions can create a linked task", 400);
      }
      const project = store.getProject(session.projectId);
      if (!project) return fail("Project not found", 404);
      if (project.archived) return fail("Restore the archived project first", 409);
      const id = store.nextTaskId("ORB");
      const now = new Date().toISOString();
      const status = input.status ? validStatus(input.status) : "In progress";
      const taskTitle = text(input.title?.trim() || session.title, "Title", 200, true);
      store.upsertTask({
        id,
        projectId: project.id,
        title: taskTitle,
        description: text(input.description ?? session.notes, "Description", 50000),
        status,
        priority: input.priority ?? "Medium",
        assignee: "Unassigned",
        label: "",
        dueDate: "",
        blocked: false,
        blockReason: "",
        nextAction: session.nextAction,
        position: Date.now(),
        createdAt: now,
        updatedAt: now,
      });
      store.upsertSession({
        ...session,
        isAgentSession: true,
        linkedTaskId: id,
        updatedAt: now,
      });
      logActivity(id, "created", `Task created from agent session "${session.title}"`);
      return { task: getTask(id), session: store.getSession(session.id)! };
    },
  };
}
