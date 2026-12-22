import * as Effect from "effect/Effect";
import * as Schema from "effect/Schema";
import {
  AdeState,
  Availability,
  GitDiff,
  GitStatus,
  Layout,
  LocalProject,
  LocalSession,
  Preferences,
  QuickCommand,
  Success,
  Worktree,
  type GitFileTarget,
  type ProjectPatch,
  type QuickCommandInput,
  type SessionPatch,
} from "@orbit/contracts/ade";
import {
  DeleteWorkflowStateResponse,
  LocalTask,
  ProvidersResponse,
  TasksState,
  WorkflowState,
  type CreateTaskFromSessionRequest,
  type CreateTaskRequest,
  type CreateWorkflowStateRequest,
  type StartTaskSessionRequest,
  type UpdateTaskRequest,
  type UpdateWorkflowStateRequest,
} from "@orbit/contracts/tasks";

const WorkflowStatesResponse = Schema.Struct({
  states: Schema.Array(WorkflowState),
});
import type {
  CreateProjectRequest,
  CreateTerminalSessionRequest,
  TerminalPreset,
} from "@orbit/contracts/domain";

const TaskSessionResult = Schema.Struct({
  task: LocalTask,
  session: LocalSession,
  concurrentWarning: Schema.optional(Schema.Boolean),
});

export class RequestError extends Schema.TaggedError<RequestError>()("RequestError", {
  message: Schema.String,
  status: Schema.Number,
}) {}

function exchange<A>(path: string, result: Schema.Decoder<A>, method = "GET", data?: unknown) {
  return Effect.tryPromise({
    try: async (signal) => {
      const body = data === undefined ? undefined : JSON.stringify(data);
      const response = await fetch("/api" + path, {
        method,
        signal,
        cache: "no-store",
        // Let small layout and preference writes finish when the renderer reloads.
        keepalive:
          method === "PUT" &&
          body !== undefined &&
          new TextEncoder().encode(body).length <= 32 * 1024,
        ...(body === undefined ? {} : { headers: { "content-type": "application/json" }, body }),
      });
      if (!response.ok) {
        const payload: unknown = await response.json().catch(() => null);
        const detail =
          payload &&
          typeof payload === "object" &&
          "error" in payload &&
          typeof payload.error === "string"
            ? payload.error
            : `Local runtime returned HTTP ${response.status}`;
        throw new RequestError({ message: detail, status: response.status });
      }
      return Schema.decodeUnknownSync(result)(await response.json());
    },
    catch: (cause) =>
      cause instanceof RequestError
        ? cause
        : new RequestError({
            status: 0,
            message:
              cause instanceof TypeError
                ? "Cannot reach the local Orbit runtime"
                : "Invalid response from the local runtime",
          }),
  });
}

const run = <A>(
  path: string,
  result: Schema.Decoder<A>,
  method?: string,
  data?: unknown,
  signal?: AbortSignal,
) => Effect.runPromise(exchange(path, result, method, data), signal ? { signal } : undefined);
const project = (id: string) => "/projects/" + encodeURIComponent(id);
const session = (id: string) => "/sessions/" + encodeURIComponent(id);
const command = (id: string) => "/commands/" + encodeURIComponent(id);
const query = (key: string, value?: string | null) =>
  value ? "?" + new URLSearchParams({ [key]: value }) : "";

export const ade = {
  state: (signal?: AbortSignal) => run("/state", AdeState, undefined, undefined, signal),
  addProject: (data: CreateProjectRequest) => run("/projects", LocalProject, "POST", data),
  patchProject: (id: string, data: typeof ProjectPatch.Type) =>
    run(project(id), LocalProject, "PATCH", data),
  deleteProject: (id: string) => run(project(id), Success, "DELETE", { confirmed: true }),
  addSession: (data: CreateTerminalSessionRequest) => run("/sessions", LocalSession, "POST", data),
  patchSession: (id: string, data: typeof SessionPatch.Type) =>
    run(session(id), LocalSession, "PATCH", data),
  openSession: (id: string) => run(session(id) + "/open", LocalSession, "POST"),
  stopSession: (id: string) => run(session(id) + "/stop", LocalSession, "POST"),
  archiveSession: (id: string, archived: boolean) =>
    run(session(id) + "/archive", LocalSession, "POST", { archived }),
  resumeSession: (
    id: string,
    options?: { readonly allowConcurrent?: boolean; readonly nativeSessionId?: string | null },
  ) => run(session(id) + "/resume", LocalSession, "POST", options ?? {}),
  createTaskFromSession: (id: string, input: CreateTaskFromSessionRequest) =>
    run(session(id) + "/create-task", TaskSessionResult, "POST", input),
  providers: (signal?: AbortSignal) =>
    run("/providers", ProvidersResponse, undefined, undefined, signal),
  tasks: (projectId?: string, signal?: AbortSignal) =>
    run("/tasks" + query("projectId", projectId), TasksState, undefined, undefined, signal),
  createTask: (input: CreateTaskRequest) => run("/tasks", LocalTask, "POST", input),
  updateTask: (id: string, input: UpdateTaskRequest) =>
    run("/tasks/" + encodeURIComponent(id), LocalTask, "PATCH", input),
  deleteTask: (id: string) => run("/tasks/" + encodeURIComponent(id), Success, "DELETE"),
  addWorkflowState: (input: CreateWorkflowStateRequest) =>
    run("/tasks/states", WorkflowState, "POST", input),
  updateWorkflowState: (id: string, input: UpdateWorkflowStateRequest) =>
    run("/tasks/states/" + encodeURIComponent(id), WorkflowState, "PATCH", input),
  reorderWorkflowStates: (ids: ReadonlyArray<string>) =>
    run("/tasks/states/reorder", WorkflowStatesResponse, "PUT", { ids }),
  deleteWorkflowState: (id: string) =>
    run("/tasks/states/" + encodeURIComponent(id), DeleteWorkflowStateResponse, "DELETE"),
  addTaskCheck: (taskId: string, text: string) =>
    run("/tasks/" + encodeURIComponent(taskId) + "/checks", LocalTask, "POST", { text }),
  updateTaskCheck: (taskId: string, checkId: string, patch: { text?: string; done?: boolean }) =>
    run(
      "/tasks/" + encodeURIComponent(taskId) + "/checks/" + encodeURIComponent(checkId),
      LocalTask,
      "PATCH",
      patch,
    ),
  deleteTaskCheck: (taskId: string, checkId: string) =>
    run(
      "/tasks/" + encodeURIComponent(taskId) + "/checks/" + encodeURIComponent(checkId),
      LocalTask,
      "DELETE",
    ),
  addTaskNote: (taskId: string, text: string) =>
    run("/tasks/" + encodeURIComponent(taskId) + "/notes", LocalTask, "POST", { text }),
  startTaskSession: (taskId: string, input: StartTaskSessionRequest) =>
    run("/tasks/" + encodeURIComponent(taskId) + "/sessions", TaskSessionResult, "POST", input),
  linkTaskSession: (taskId: string, sessionId: string) =>
    run("/tasks/" + encodeURIComponent(taskId) + "/sessions/link", TaskSessionResult, "POST", {
      sessionId,
    }),
  unlinkTaskSession: (taskId: string, sessionId: string) =>
    run("/tasks/" + encodeURIComponent(taskId) + "/sessions/unlink", TaskSessionResult, "POST", {
      sessionId,
    }),
  restart: (id: string) => run(session(id) + "/restart", LocalSession, "POST"),
  closeSession: (id: string, confirmed: boolean) =>
    run(session(id), Success, "DELETE", { confirmed }),
  closeExited: (id?: string) =>
    run("/sessions/close-exited" + query("project", id), Success, "POST"),
  layout: (id: string, path?: string | null, signal?: AbortSignal) =>
    run(project(id) + "/layout" + query("path", path), Layout, undefined, undefined, signal),
  saveLayout: (id: string, layout: Layout, path?: string | null) =>
    run(project(id) + "/layout" + query("path", path), Layout, "PUT", layout),
  git: (id: string, path?: string | null, signal?: AbortSignal) =>
    run(project(id) + "/git" + query("path", path), GitStatus, undefined, undefined, signal),
  diff: (id: string, input: typeof GitFileTarget.Type) =>
    run(project(id) + "/diff", GitDiff, "POST", input),
  stage: (id: string, input: typeof GitFileTarget.Type) =>
    run(project(id) + "/stage", Success, "POST", input),
  createWorktree: (id: string, name: string, base: string) =>
    run(project(id) + "/worktrees", Worktree, "POST", { name, base }),
  removeWorktree: (id: string, path: string, force: boolean) =>
    run(project(id) + "/worktrees", Success, "DELETE", { path, force }),
  savePreferences: (preferences: Preferences) =>
    run("/preferences", Preferences, "PUT", preferences),
  availability: (preset: TerminalPreset) => run("/presets/" + preset, Availability),
  saveCommand: (id: string | undefined, input: typeof QuickCommandInput.Type) =>
    run(id ? command(id) : "/commands", QuickCommand, id ? "PUT" : "POST", input),
  deleteCommand: (id: string) => run(command(id), Success, "DELETE"),
  clearSnapshots: () => run("/snapshots/exited", Success, "DELETE"),
};

export const errorMessage = (cause: unknown) =>
  cause instanceof Error ? cause.message : String(cause);
