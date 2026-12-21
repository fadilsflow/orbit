import * as Schema from "effect/Schema";

export const WorkspaceRole = Schema.Literals(["Owner", "Admin", "Manager", "Developer", "Viewer"]);
export type WorkspaceRole = typeof WorkspaceRole.Type;

export const TaskStatus = Schema.Literals(["todo", "in_progress", "review", "done"]);
export type TaskStatus = typeof TaskStatus.Type;

export const ReadinessStatus = Schema.Literals(["pending", "verified", "failed", "not_applicable"]);
export type ReadinessStatus = typeof ReadinessStatus.Type;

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

export const SessionSummary = Schema.Struct({
  id: Schema.String,
  projectId: Schema.String,
  provider: Schema.Literals(["codex", "claude", "generic-cli"]),
  title: Schema.String,
  status: Schema.Literals(["idle", "running", "awaiting_approval", "stopped"]),
  linkedTaskId: Schema.NullOr(Schema.String),
  updatedAt: Schema.String,
});
export type SessionSummary = typeof SessionSummary.Type;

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
