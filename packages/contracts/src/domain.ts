import * as Schema from "effect/Schema";

export const WorkspaceRole = Schema.Literals(["Owner", "Admin", "Manager", "Developer", "Viewer"]);
export type WorkspaceRole = typeof WorkspaceRole.Type;

export const TaskStatus = Schema.Literals(["todo", "in_progress", "review", "done"]);
export type TaskStatus = typeof TaskStatus.Type;

export const ReadinessStatus = Schema.Literals(["pending", "verified", "failed", "not_applicable"]);
export type ReadinessStatus = typeof ReadinessStatus.Type;

export const TerminalPreset = Schema.Literals([
  "shell",
  "claude",
  "codex",
  "antigravity",
  "opencode",
  "custom",
]);
export type TerminalPreset = typeof TerminalPreset.Type;
export const TerminalAgent = Schema.Literals(["codex", "antigravity", "claude", "opencode"]);
export type TerminalAgent = typeof TerminalAgent.Type;
export const AgentActivity = Schema.Literals(["working", "waiting", "done", "error"]);
export type AgentActivity = typeof AgentActivity.Type;

export const TerminalSessionStatus = Schema.Literals(["running", "idle", "exited", "error"]);
export type TerminalSessionStatus = typeof TerminalSessionStatus.Type;

export const SplitDirection = Schema.Literals(["horizontal", "vertical"]);
export type SplitDirection = typeof SplitDirection.Type;

export const HealthResponse = Schema.Struct({
  service: Schema.Literals(["orbit-server", "orbit-api"]),
  status: Schema.Literals(["ok"]),
  version: Schema.String,
  timestamp: Schema.String,
});
export type HealthResponse = typeof HealthResponse.Type;

export const Project = Schema.Struct({
  id: Schema.String,
  workspaceId: Schema.String,
  name: Schema.String,
  repoPath: Schema.NullOr(Schema.String),
  reportedProgress: Schema.Number,
  createdAt: Schema.String,
});
export type Project = typeof Project.Type;

export const CreateProjectRequest = Schema.Struct({
  name: Schema.String,
  repoPath: Schema.String,
});
export type CreateProjectRequest = typeof CreateProjectRequest.Type;

export const Task = Schema.Struct({
  id: Schema.String,
  projectId: Schema.String,
  title: Schema.String,
  status: TaskStatus,
  assigneeId: Schema.NullOr(Schema.String),
  deadline: Schema.NullOr(Schema.String),
});
export type Task = typeof Task.Type;

export const ReadinessCheck = Schema.Struct({
  id: Schema.String,
  projectId: Schema.String,
  label: Schema.String,
  status: ReadinessStatus,
});
export type ReadinessCheck = typeof ReadinessCheck.Type;

export const TerminalSession = Schema.Struct({
  id: Schema.String,
  projectId: Schema.String,
  title: Schema.String,
  preset: TerminalPreset,
  command: Schema.NullOr(Schema.String),
  cwd: Schema.String,
  worktreePath: Schema.NullOr(Schema.String),
  branch: Schema.NullOr(Schema.String),
  status: TerminalSessionStatus,
  exitCode: Schema.NullOr(Schema.Number),
  linkedTaskId: Schema.NullOr(Schema.String),
  createdAt: Schema.String,
  updatedAt: Schema.String,
});
export type TerminalSession = typeof TerminalSession.Type;

export const TerminalResume = Schema.Struct({ id: Schema.NullOr(Schema.String) });
export type TerminalResume = typeof TerminalResume.Type;

export const CreateTerminalSessionRequest = Schema.Struct({
  projectId: Schema.String,
  title: Schema.optional(Schema.String),
  preset: TerminalPreset,
  command: Schema.optional(Schema.NullOr(Schema.String)),
  worktreePath: Schema.optional(Schema.NullOr(Schema.String)),
  inheritFromSessionId: Schema.optional(Schema.String),
  resume: Schema.optional(TerminalResume),
  branch: Schema.optional(Schema.NullOr(Schema.String)),
  linkedTaskId: Schema.optional(Schema.NullOr(Schema.String)),
  initialPrompt: Schema.optional(Schema.String),
  nativeSessionId: Schema.optional(Schema.NullOr(Schema.String)),
  cols: Schema.optional(Schema.Number),
  rows: Schema.optional(Schema.Number),
});
export type CreateTerminalSessionRequest = typeof CreateTerminalSessionRequest.Type;

export const UpdateTerminalSessionRequest = Schema.Struct({
  title: Schema.optional(Schema.String),
  linkedTaskId: Schema.optional(Schema.NullOr(Schema.String)),
});
export type UpdateTerminalSessionRequest = typeof UpdateTerminalSessionRequest.Type;

export const SplitPaneLeaf = Schema.Struct({
  type: Schema.Literal("leaf"),
  paneId: Schema.String,
  sessionId: Schema.String,
});
export type SplitPaneLeaf = typeof SplitPaneLeaf.Type;

export interface SplitPaneBranch {
  readonly type: "split";
  readonly splitId: string;
  readonly direction: SplitDirection;
  readonly ratio: number;
  readonly first: SplitLayoutNode;
  readonly second: SplitLayoutNode;
}

export type SplitLayoutNode = SplitPaneLeaf | SplitPaneBranch;

export const SplitLayoutNode: Schema.Codec<SplitLayoutNode> = Schema.Union([
  SplitPaneLeaf,
  Schema.Struct({
    type: Schema.Literal("split"),
    splitId: Schema.String,
    direction: SplitDirection,
    ratio: Schema.Number,
    first: Schema.suspend((): Schema.Codec<SplitLayoutNode> => SplitLayoutNode),
    second: Schema.suspend((): Schema.Codec<SplitLayoutNode> => SplitLayoutNode),
  }),
]);

export const TerminalClientFrame = Schema.Union([
  Schema.Struct({
    type: Schema.Literal("input"),
    sessionId: Schema.String,
    data: Schema.String,
  }),
  Schema.Struct({
    type: Schema.Literal("resize"),
    sessionId: Schema.String,
    cols: Schema.Number,
    rows: Schema.Number,
  }),
  Schema.Struct({
    type: Schema.Literal("ack"),
    sessionId: Schema.String,
    sequence: Schema.Number,
  }),
  Schema.Struct({
    type: Schema.Literal("attach"),
    sessionId: Schema.String,
    lastSequence: Schema.optional(Schema.Number),
  }),
  Schema.Struct({
    type: Schema.Literal("detach"),
    sessionId: Schema.String,
  }),
]);
export type TerminalClientFrame = typeof TerminalClientFrame.Type;

export const TerminalServerFrame = Schema.Union([
  Schema.Struct({
    type: Schema.Literal("agent-activity"),
    sessionId: Schema.String,
    agent: TerminalAgent,
    activity: Schema.NullOr(AgentActivity),
  }),
  Schema.Struct({
    type: Schema.Literal("output"),
    sessionId: Schema.String,
    sequence: Schema.Number,
    data: Schema.String,
  }),
  Schema.Struct({
    type: Schema.Literal("snapshot"),
    sessionId: Schema.String,
    sequence: Schema.Number,
    data: Schema.String,
    truncated: Schema.Boolean,
    size: Schema.optional(Schema.Struct({ cols: Schema.Number, rows: Schema.Number })),
  }),
  Schema.Struct({
    type: Schema.Literal("geometry"),
    sessionId: Schema.String,
    cols: Schema.Number,
    rows: Schema.Number,
  }),
  Schema.Struct({
    type: Schema.Literal("status"),
    sessionId: Schema.String,
    closePane: Schema.optional(Schema.Boolean),
    title: Schema.optional(Schema.String),
    status: TerminalSessionStatus,
    exitCode: Schema.NullOr(Schema.Number),
  }),
  Schema.Struct({
    type: Schema.Literal("error"),
    sessionId: Schema.NullOr(Schema.String),
    code: Schema.String,
    message: Schema.String,
  }),
]);
export type TerminalServerFrame = typeof TerminalServerFrame.Type;

export interface ProjectMetrics {
  readonly reportedProgress: number;
  readonly completedTaskRatio: number | null;
  readonly verifiedReadinessRatio: number | null;
}

export function computeProjectMetrics(input: {
  readonly reportedProgress: number;
  readonly tasks: ReadonlyArray<Pick<Task, "status">>;
  readonly readinessChecks: ReadonlyArray<Pick<ReadinessCheck, "status">>;
}): ProjectMetrics {
  const totalTasks = input.tasks.length;
  const completedTasks = input.tasks.filter((task) => task.status === "done").length;

  const applicableChecks = input.readinessChecks.filter(
    (check) => check.status !== "not_applicable",
  );
  const verifiedChecks = applicableChecks.filter((check) => check.status === "verified").length;

  return {
    reportedProgress: Math.min(100, Math.max(0, input.reportedProgress)),
    completedTaskRatio: totalTasks === 0 ? null : completedTasks / totalTasks,
    verifiedReadinessRatio:
      applicableChecks.length === 0 ? null : verifiedChecks / applicableChecks.length,
  };
}

export function formatRatioPercent(ratio: number | null): string {
  if (ratio === null) return "N/A";
  return `${Math.round(ratio * 100)}%`;
}
