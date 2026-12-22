import { lstat } from "node:fs/promises";
import { extname, join } from "node:path";
import * as ByteSize from "effect/ByteSize";
import * as Effect from "effect/Effect";
import * as Schema from "effect/Schema";
import * as Semaphore from "effect/Semaphore";
import {
  HttpIncomingMessage,
  HttpRouter,
  HttpServerRequest,
  HttpServerResponse as Response,
} from "effect/http";
import {
  Confirmation,
  CreateWorktree,
  GitFileTarget,
  Layout,
  Preferences,
  TerminalHookEvent,
  ProjectPatch,
  QuickCommandInput,
  SessionPatch,
  WorktreeRemoval,
} from "@orbit/contracts/ade";
import {
  CreateProjectRequest,
  CreateTerminalSessionRequest,
  TerminalPreset,
} from "@orbit/contracts/domain";
import {
  ArchiveSessionRequest,
  CreateChecklistItemRequest,
  CreateTaskFromSessionRequest,
  CreateTaskNoteRequest,
  CreateTaskRequest,
  CreateWorkflowStateRequest,
  LinkTaskSessionRequest,
  ReorderWorkflowStatesRequest,
  ResumeSessionRequest,
  StartTaskSessionRequest,
  UnlinkTaskSessionRequest,
  UpdateChecklistItemRequest,
  UpdateTaskRequest,
  UpdateWorkflowStateRequest,
} from "@orbit/contracts/tasks";
import { AdeFailure, fail } from "./failure.ts";
import { createTaskService } from "./tasks.ts";
import type { TerminalManager } from "./terminals.ts";
import { terminalSocket } from "./transport.ts";
import type { createWorkspace } from "./workspace.ts";

const ok = { ok: true } as const;
const problem = (status: number, error: string) => Response.jsonUnsafe({ error }, { status });
const privateHeaders = {
  "cache-control": "no-store",
  "x-content-type-options": "nosniff",
  "referrer-policy": "no-referrer",
};
const csp =
  "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: https://github.com https://avatars.githubusercontent.com; font-src 'self'; connect-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'self'";

function allowed(
  request: HttpServerRequest.HttpServerRequest,
  ports: ReadonlySet<string>,
  socket = false,
) {
  const host = request.headers.host;
  if (
    !host ||
    !/^(127\.0\.0\.1|localhost|\[::1\]):\d+$/.test(host) ||
    !ports.has(host.slice(host.lastIndexOf(":") + 1))
  )
    return false;
  if (request.headers["sec-fetch-site"] === "cross-site") return false;
  const { origin } = request.headers;
  if (!origin) return !socket && (request.method === "GET" || !request.headers["sec-fetch-site"]);
  return origin === "http://" + host;
}

function url(request: HttpServerRequest.HttpServerRequest) {
  return new URL(request.url, "http://orbit.local");
}

function body<A>(request: HttpServerRequest.HttpServerRequest, schema: Schema.Decoder<A>) {
  return Effect.gen(function* () {
    if (!/^application\/json(?:;|$)/i.test(request.headers["content-type"] ?? "")) {
      return yield* new AdeFailure({ status: 415, message: "Expected application/json" });
    }
    const source = yield* request.text.pipe(
      Effect.provideService(HttpIncomingMessage.MaxBodySize, ByteSize.kibibytes(128)),
      Effect.mapError(() => new AdeFailure({ status: 400, message: "Cannot read request body" })),
    );
    if (Buffer.byteLength(source) > 128 * 1024)
      return yield* new AdeFailure({ status: 413, message: "Request is too large" });
    return yield* Effect.try({
      try: () =>
        Schema.decodeUnknownSync(schema, { onExcessProperty: "error" })(JSON.parse(source)),
      catch: () => new AdeFailure({ status: 400, message: "Invalid request data" }),
    });
  });
}

export function makeRoutes(
  workspace: ReturnType<typeof createWorkspace>,
  terminals: TerminalManager,
  ports: ReadonlySet<string>,
  webDir: string,
  tasks?: ReturnType<typeof createTaskService>,
) {
  const taskService = tasks;
  const requireTasks = () => taskService ?? fail("Task service is unavailable", 503);
  const mutex = Semaphore.makeUnsafe(1);
  const operation = <A>(work: () => A | Promise<A>) =>
    Effect.tryPromise({
      try: async () => work(),
      catch: (cause) => {
        if (cause instanceof AdeFailure) return cause;
        console.error("Orbit local request failed", cause);
        return new AdeFailure({ status: 500, message: "Local runtime operation failed" });
      },
    });
  const route = <A, R>(
    method: "GET" | "POST" | "PATCH" | "PUT" | "DELETE",
    path: `/${string}`,
    run: (
      request: HttpServerRequest.HttpServerRequest,
      id: string,
    ) => Effect.Effect<A, AdeFailure, R>,
  ) =>
    HttpRouter.route(method, path, (request) =>
      Effect.gen(function* () {
        if (!allowed(request, ports)) return problem(403, "Local Orbit origin required");
        const { id = "" } = yield* HttpRouter.params;
        const work = run(request, id);
        const value = yield* method === "GET" ? work : mutex.withPermit(work);
        return Response.jsonUnsafe(value ?? ok, { headers: privateHeaders });
      }).pipe(
        Effect.catchTag("AdeFailure", (error) =>
          Effect.succeed(problem(error.status, error.message)),
        ),
      ),
    );
  const input = <A, B>(
    method: "POST" | "PATCH" | "PUT" | "DELETE",
    path: `/${string}`,
    schema: Schema.Decoder<A>,
    run: (id: string, data: A) => B | Promise<B>,
  ) =>
    route(method, path, (request, id) =>
      body(request, schema).pipe(Effect.flatMap((value) => operation(() => run(id, value)))),
    );
  return HttpRouter.addAll([
    route("GET", "/api/health", () =>
      Effect.succeed({
        service: "orbit-server",
        status: "ok",
        version: "0.1.0",
        timestamp: new Date().toISOString(),
      }),
    ),
    route("GET", "/api/state", () => mutex.withPermit(operation(workspace.state))),
    input("POST", "/api/hooks/prompt-title", TerminalHookEvent, (_, data) =>
      terminals.applyHookEvent(data),
    ),
    route("GET", "/api/projects", () => operation(workspace.projects)),
    input("POST", "/api/projects", CreateProjectRequest, (_, data) =>
      workspace.createProject(data),
    ),
    input("PATCH", "/api/projects/:id", ProjectPatch, workspace.patchProject),
    input("DELETE", "/api/projects/:id", Confirmation, (id, data) =>
      workspace.deleteProject(id, data.confirmed),
    ),
    route("GET", "/api/sessions", () => operation(() => workspace.sessions())),
    route("GET", "/api/projects/:id/sessions", (_, id) => operation(() => workspace.sessions(id))),
    input("POST", "/api/sessions", CreateTerminalSessionRequest, (_, data) =>
      workspace.createSession(data),
    ),
    input("PATCH", "/api/sessions/:id", SessionPatch, workspace.patchSession),
    route("POST", "/api/sessions/:id/open", (_, id) => operation(() => workspace.openSession(id))),
    route("POST", "/api/sessions/:id/stop", (_, id) => operation(() => workspace.stopSession(id))),
    input("POST", "/api/sessions/:id/archive", ArchiveSessionRequest, (id, data) =>
      workspace.archiveSession(id, data.archived),
    ),
    input("POST", "/api/sessions/:id/resume", ResumeSessionRequest, (id, data) =>
      workspace.resumeSession(id, {
        ...(data.allowConcurrent !== undefined ? { allowConcurrent: data.allowConcurrent } : {}),
        ...(data.nativeSessionId !== undefined ? { nativeSessionId: data.nativeSessionId } : {}),
      }),
    ),
    input("POST", "/api/sessions/:id/create-task", CreateTaskFromSessionRequest, (id, data) =>
      requireTasks().createTaskFromSession(id, data),
    ),
    route("POST", "/api/sessions/:id/restart", (_, id) => operation(() => workspace.restart(id))),
    input("DELETE", "/api/sessions/:id", Confirmation, (id, data) =>
      workspace.closeSession(id, data.confirmed),
    ),
    route("POST", "/api/sessions/close-exited", (request) =>
      operation(() => workspace.closeExited(url(request).searchParams.get("project") ?? undefined)),
    ),
    route("GET", "/api/providers", () =>
      operation(async () => ({ providers: await workspace.providers() })),
    ),
    route("GET", "/api/tasks", (request) =>
      operation(() => requireTasks().list(url(request).searchParams.get("projectId") ?? undefined)),
    ),
    input("POST", "/api/tasks", CreateTaskRequest, (_, data) => requireTasks().create(data)),
    input("POST", "/api/tasks/states", CreateWorkflowStateRequest, (_, data) =>
      requireTasks().addState(data),
    ),
    input("PUT", "/api/tasks/states/reorder", ReorderWorkflowStatesRequest, (_, data) =>
      requireTasks().reorderStates(data.ids),
    ),
    input("PATCH", "/api/tasks/states/:id", UpdateWorkflowStateRequest, (id, data) =>
      requireTasks().updateState(id, data),
    ),
    route("DELETE", "/api/tasks/states/:id", (_, id) =>
      operation(() => requireTasks().deleteState(id)),
    ),
    route("GET", "/api/tasks/:id", (_, id) => operation(() => requireTasks().get(id))),
    input("PATCH", "/api/tasks/:id", UpdateTaskRequest, (id, data) =>
      requireTasks().update(id, data),
    ),
    route("DELETE", "/api/tasks/:id", (_, id) => operation(() => requireTasks().remove(id))),
    input("POST", "/api/tasks/:id/checks", CreateChecklistItemRequest, (id, data) =>
      requireTasks().addCheck(id, data.text),
    ),
    route("PATCH", "/api/tasks/:id/checks/:checkId", (request, id) =>
      Effect.gen(function* () {
        const { checkId = "" } = yield* HttpRouter.params;
        const data = yield* body(request, UpdateChecklistItemRequest);
        return yield* operation(() => requireTasks().updateCheck(id, checkId, data));
      }),
    ),
    route("DELETE", "/api/tasks/:id/checks/:checkId", (_, id) =>
      Effect.gen(function* () {
        const { checkId = "" } = yield* HttpRouter.params;
        return yield* operation(() => requireTasks().deleteCheck(id, checkId));
      }),
    ),
    input("POST", "/api/tasks/:id/notes", CreateTaskNoteRequest, (id, data) =>
      requireTasks().addNote(id, data.text),
    ),
    input("POST", "/api/tasks/:id/sessions", StartTaskSessionRequest, (id, data) =>
      requireTasks().startSession(id, data),
    ),
    input("POST", "/api/tasks/:id/sessions/link", LinkTaskSessionRequest, (id, data) =>
      requireTasks().linkSession(id, data.sessionId),
    ),
    input("POST", "/api/tasks/:id/sessions/unlink", UnlinkTaskSessionRequest, (id, data) =>
      requireTasks().unlinkSession(id, data.sessionId),
    ),
    route("GET", "/api/projects/:id/layout", (request, id) =>
      // A renderer can reload while its last layout write is still committing.
      mutex.withPermit(
        operation(() => workspace.layout(id, url(request).searchParams.get("path"))),
      ),
    ),
    route("PUT", "/api/projects/:id/layout", (request, id) =>
      Effect.flatMap(body(request, Layout), (data) =>
        operation(() => workspace.saveLayout(id, data, url(request).searchParams.get("path"))),
      ),
    ),
    route("GET", "/api/projects/:id/git", (request, id) =>
      operation(() => workspace.git(id, url(request).searchParams.get("path") ?? undefined)),
    ),
    input("POST", "/api/projects/:id/diff", GitFileTarget, workspace.diff),
    input("POST", "/api/projects/:id/stage", GitFileTarget, workspace.stage),
    input("POST", "/api/projects/:id/worktrees", CreateWorktree, workspace.createWorktree),
    input("DELETE", "/api/projects/:id/worktrees", WorktreeRemoval, workspace.removeWorktree),
    input("PUT", "/api/preferences", Preferences, (_, data) => workspace.preferences(data)),
    route("GET", "/api/presets/:id", (_, id) =>
      operation(() => {
        if (!Schema.is(TerminalPreset)(id)) return fail("Unknown preset", 404);
        return workspace.availability(id);
      }),
    ),
    input("POST", "/api/commands", QuickCommandInput, (_, data) =>
      workspace.saveCommand(undefined, data),
    ),
    input("PUT", "/api/commands/:id", QuickCommandInput, workspace.saveCommand),
    route("DELETE", "/api/commands/:id", (_, id) => operation(() => workspace.deleteCommand(id))),
    route("DELETE", "/api/snapshots/exited", () => operation(workspace.clearSnapshots)),
    HttpRouter.route("GET", "/api/ws/terminals", (request) =>
      allowed(request, ports, true)
        ? terminalSocket(request, terminals)
        : Effect.succeed(problem(403, "Local Orbit origin required")),
    ),
    HttpRouter.route("GET", "/*", (request) =>
      Effect.gen(function* () {
        if (!allowed(request, ports)) return problem(403, "Local Orbit origin required");
        const path = url(request).pathname;
        if (path.startsWith("/api/")) return problem(404, "Endpoint not found");
        if (!/^\/(?:assets\/)?[a-zA-Z0-9_.-]*$/.test(path) || /(?:^|\/)\.{1,2}$/.test(path))
          return problem(404, "Not found");
        const asset = join(webDir, path === "/" || !extname(path) ? "index.html" : path);
        const info = yield* Effect.promise(() =>
          lstat(asset).catch((cause: NodeJS.ErrnoException) => {
            if (cause.code === "ENOENT") return null;
            throw cause;
          }),
        );
        if (!info?.isFile())
          return problem(
            404,
            "Web build unavailable. Run vp run build or use the Vite dev server.",
          );
        return yield* Response.file(asset, {
          headers: { ...privateHeaders, "content-security-policy": csp },
        });
      }),
    ),
  ]);
}
