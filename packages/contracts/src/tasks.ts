import * as Schema from "effect/Schema";
import { TerminalAgent } from "./domain.ts";

export const TaskPriority = Schema.Literals(["Urgent", "High", "Medium", "Low"]);
export type TaskPriority = typeof TaskPriority.Type;

export const taskPriorities = ["Urgent", "High", "Medium", "Low"] as const;
export const taskLabels = ["bug", "enhancement", "documentation", "research"] as const;

export const workflowStateColors = [
  "#9d9d9d", // gray
  "#3b82f6", // blue
  "#0ea5e9", // sky
  "#a855f7", // purple
  "#f59e0b", // orange
  "#10b981", // emerald
  "#f43f5e", // pink/rose
  "#6b7280", // slate
  "#d4b2a1", // taupe/peach
  "#16a34a", // green
  "#d4a017", // gold
] as const;

export const workflowStateIcons = [
  "circle",
  "circle-dot",
  "circle-half",
  "circle-dashed",
  "circle-ellipsis",
  "circle-check",
  "timer",
  "flag",
  "circle-alert",
  "circle-pause",
  "circle-play",
  "circle-check-filled",
  "ban",
] as const;
export type WorkflowStateIcon = (typeof workflowStateIcons)[number];

export const defaultWorkflowStates = [
  {
    id: "state-backlog",
    name: "Backlog",
    color: "#858585",
    symbol: "◌",
    position: 0,
    isDefault: true,
    isClosed: false,
  },
  {
    id: "state-todo",
    name: "Todo",
    color: "#b5b5b5",
    symbol: "○",
    position: 1,
    isDefault: true,
    isClosed: false,
  },
  {
    id: "state-in-progress",
    name: "In progress",
    color: "#d7ba7d",
    symbol: "◐",
    position: 2,
    isDefault: true,
    isClosed: false,
  },
  {
    id: "state-review",
    name: "Review",
    color: "#c586c0",
    symbol: "◉",
    position: 3,
    isDefault: true,
    isClosed: false,
  },
  {
    id: "state-done",
    name: "Done",
    color: "#6a9955",
    symbol: "✓",
    position: 4,
    isDefault: true,
    isClosed: true,
  },
] as const;

export const WorkflowState = Schema.Struct({
  id: Schema.String,
  name: Schema.String,
  color: Schema.String,
  symbol: Schema.String,
  position: Schema.Number,
  isDefault: Schema.Boolean,
  isClosed: Schema.Boolean,
  createdAt: Schema.String,
});
export type WorkflowState = typeof WorkflowState.Type;

export const TaskChecklistItem = Schema.Struct({
  id: Schema.String,
  taskId: Schema.String,
  text: Schema.String,
  done: Schema.Boolean,
  position: Schema.Number,
});
export type TaskChecklistItem = typeof TaskChecklistItem.Type;

export const TaskNote = Schema.Struct({
  id: Schema.String,
  taskId: Schema.String,
  text: Schema.String,
  createdAt: Schema.String,
});
export type TaskNote = typeof TaskNote.Type;

export const TaskActivity = Schema.Struct({
  id: Schema.String,
  taskId: Schema.String,
  kind: Schema.String,
  text: Schema.String,
  createdAt: Schema.String,
});
export type TaskActivity = typeof TaskActivity.Type;

export const LocalTask = Schema.Struct({
  id: Schema.String,
  projectId: Schema.String,
  title: Schema.String,
  description: Schema.String,
  status: Schema.String,
  priority: TaskPriority,
  assignee: Schema.String,
  label: Schema.String,
  dueDate: Schema.String,
  blocked: Schema.Boolean,
  blockReason: Schema.String,
  nextAction: Schema.String,
  position: Schema.Number,
  checks: Schema.Array(TaskChecklistItem),
  notes: Schema.Array(TaskNote),
  activity: Schema.Array(TaskActivity),
  createdAt: Schema.String,
  updatedAt: Schema.String,
});
export type LocalTask = typeof LocalTask.Type;

export const ProviderCapability = Schema.Struct({
  provider: TerminalAgent,
  label: Schema.String,
  executable: Schema.String,
  resolved: Schema.NullOr(Schema.String),
  available: Schema.Boolean,
  supportsInitialPrompt: Schema.Boolean,
  supportsExactResume: Schema.Boolean,
  supportsAssignedSessionId: Schema.Boolean,
  supportsResumePicker: Schema.Boolean,
  resumeNote: Schema.String,
});
export type ProviderCapability = typeof ProviderCapability.Type;

export const ProvidersResponse = Schema.Struct({
  providers: Schema.Array(ProviderCapability),
});
export type ProvidersResponse = typeof ProvidersResponse.Type;

export const TasksState = Schema.Struct({
  tasks: Schema.Array(LocalTask),
  states: Schema.Array(WorkflowState),
  providers: Schema.Array(ProviderCapability),
});
export type TasksState = typeof TasksState.Type;

export const CreateTaskRequest = Schema.Struct({
  projectId: Schema.String,
  title: Schema.String,
  description: Schema.optional(Schema.String),
  status: Schema.optional(Schema.String),
  priority: Schema.optional(TaskPriority),
  assignee: Schema.optional(Schema.String),
  label: Schema.optional(Schema.String),
  dueDate: Schema.optional(Schema.String),
});
export type CreateTaskRequest = typeof CreateTaskRequest.Type;

export const UpdateTaskRequest = Schema.Struct({
  title: Schema.optional(Schema.String),
  description: Schema.optional(Schema.String),
  status: Schema.optional(Schema.String),
  priority: Schema.optional(TaskPriority),
  assignee: Schema.optional(Schema.String),
  label: Schema.optional(Schema.String),
  dueDate: Schema.optional(Schema.String),
  blocked: Schema.optional(Schema.Boolean),
  blockReason: Schema.optional(Schema.String),
  nextAction: Schema.optional(Schema.String),
  position: Schema.optional(Schema.Number),
});
export type UpdateTaskRequest = typeof UpdateTaskRequest.Type;

export const CreateWorkflowStateRequest = Schema.Struct({
  name: Schema.String,
  color: Schema.optional(Schema.String),
  symbol: Schema.optional(Schema.String),
  isClosed: Schema.optional(Schema.Boolean),
});
export type CreateWorkflowStateRequest = typeof CreateWorkflowStateRequest.Type;

export const UpdateWorkflowStateRequest = Schema.Struct({
  name: Schema.optional(Schema.String),
  color: Schema.optional(Schema.String),
  symbol: Schema.optional(Schema.String),
  isClosed: Schema.optional(Schema.Boolean),
});
export type UpdateWorkflowStateRequest = typeof UpdateWorkflowStateRequest.Type;

export const ReorderWorkflowStatesRequest = Schema.Struct({
  ids: Schema.Array(Schema.String),
});
export type ReorderWorkflowStatesRequest = typeof ReorderWorkflowStatesRequest.Type;

export const DeleteWorkflowStateResponse = Schema.Struct({
  states: Schema.Array(WorkflowState),
  movedTo: Schema.NullOr(Schema.String),
  movedCount: Schema.Number,
});
export type DeleteWorkflowStateResponse = typeof DeleteWorkflowStateResponse.Type;

export const CreateChecklistItemRequest = Schema.Struct({
  text: Schema.String,
});

export const UpdateChecklistItemRequest = Schema.Struct({
  text: Schema.optional(Schema.String),
  done: Schema.optional(Schema.Boolean),
});

export const CreateTaskNoteRequest = Schema.Struct({
  text: Schema.String,
});

export const StartTaskSessionRequest = Schema.Struct({
  provider: TerminalAgent,
  instructions: Schema.optional(Schema.String),
  includeContext: Schema.optional(Schema.Boolean),
  moveToInProgress: Schema.optional(Schema.Boolean),
  title: Schema.optional(Schema.String),
  cols: Schema.optional(Schema.Number),
  rows: Schema.optional(Schema.Number),
});
export type StartTaskSessionRequest = typeof StartTaskSessionRequest.Type;

export const LinkTaskSessionRequest = Schema.Struct({
  sessionId: Schema.String,
});

export const UnlinkTaskSessionRequest = Schema.Struct({
  sessionId: Schema.String,
});

export const ArchiveSessionRequest = Schema.Struct({
  archived: Schema.Boolean,
});

export const ResumeSessionRequest = Schema.Struct({
  allowConcurrent: Schema.optional(Schema.Boolean),
  nativeSessionId: Schema.optional(Schema.NullOr(Schema.String)),
});

export const CreateTaskFromSessionRequest = Schema.Struct({
  title: Schema.optional(Schema.String),
  description: Schema.optional(Schema.String),
  status: Schema.optional(Schema.String),
  priority: Schema.optional(TaskPriority),
});
export type CreateTaskFromSessionRequest = typeof CreateTaskFromSessionRequest.Type;

export const workflowStateNamePattern = /^[\p{L}\p{N} _-]{1,40}$/u;

export function isAgentPreset(preset: string): preset is TerminalAgent {
  return (
    preset === "codex" || preset === "claude" || preset === "antigravity" || preset === "opencode"
  );
}

export function isTaskAgentSession(session: {
  readonly preset: string;
  readonly isAgentSession?: boolean | undefined;
  readonly detectedAgent?: string | undefined;
}): boolean {
  return Boolean(
    session.isAgentSession ||
    isAgentPreset(session.preset) ||
    (session.detectedAgent && isAgentPreset(session.detectedAgent)),
  );
}

export function buildTaskContextPrompt(
  task: Pick<LocalTask, "id" | "title" | "description" | "checks" | "nextAction">,
  options: { readonly includeContext: boolean; readonly instructions?: string },
): string {
  const parts: string[] = [];
  if (options.includeContext) {
    parts.push(`Task: ${task.id} — ${task.title}`);
    if (task.description.trim()) parts.push(task.description.trim());
    if (task.checks.length > 0) {
      parts.push(
        "Acceptance criteria:\n" +
          task.checks.map((check) => `- [${check.done ? "x" : " "}] ${check.text}`).join("\n"),
      );
    }
    if (task.nextAction.trim()) parts.push(`Next action: ${task.nextAction.trim()}`);
  }
  const extra = options.instructions?.trim();
  if (extra) parts.push(extra);
  return parts.join("\n\n");
}
