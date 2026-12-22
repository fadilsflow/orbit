import { mkdirSync, realpathSync } from "node:fs";
import { createServer } from "node:http";
import { homedir } from "node:os";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { NodeHttpServer, NodeRuntime } from "@effect/platform-node";
import * as Effect from "effect/Effect";
import * as Layer from "effect/Layer";
import { HttpRouter } from "effect/http";
import { parsePort } from "@orbit/shared/env";
import { makeRoutes } from "./http.ts";
import { openLocalStore } from "./storage.ts";
import { createTaskService } from "./tasks.ts";
import { createTerminalManager } from "./terminals.ts";
import { createWorkspace } from "./workspace.ts";

const host = "127.0.0.1";
const port = parsePort(process.env.ORBIT_SERVER_PORT, 4170);
const webPort = parsePort(process.env.ORBIT_WEB_PORT, 5173);
const configuredDir = resolve(process.env.ORBIT_HOME ?? join(homedir(), ".orbit"));
const webDir = fileURLToPath(new URL("../../web/dist", import.meta.url));

const program = Effect.gen(function* () {
  const dataDir = yield* Effect.sync(() => {
    mkdirSync(configuredDir, { recursive: true, mode: 0o700 });
    return realpathSync(configuredDir);
  });
  const store = yield* Effect.acquireRelease(
    Effect.sync(() => openLocalStore(join(dataDir, "local.sqlite"))),
    (store) => Effect.sync(store.close),
  );
  yield* Effect.acquireRelease(
    Effect.sync(() => store.claimRuntime(process.pid)),
    (release) => Effect.sync(release),
  );
  yield* Effect.sync(store.finishInterrupted);
  const terminals = yield* Effect.acquireRelease(
    Effect.sync(() => createTerminalManager(store, port)),
    (manager) => Effect.promise(manager.close),
  );
  const workspace = createWorkspace(store, terminals, dataDir);
  const taskService = createTaskService(store, workspace, terminals);
  const routes = makeRoutes(
    workspace,
    terminals,
    new Set([String(port), String(webPort)]),
    webDir,
    taskService,
  );
  const platform = NodeHttpServer.layer(
    () => createServer({ requestTimeout: 15000, headersTimeout: 6000 }),
    {
      host,
      port,
      gracefulShutdownTimeout: "500 millis",
      websocket: { maxPayload: 96 * 1024, highWaterMark: 96 * 1024 },
    },
  );
  yield* Layer.launch(
    HttpRouter.serve(routes, { disableLogger: true }).pipe(Layer.provide(platform)),
  );
}).pipe(Effect.scoped);

NodeRuntime.runMain(program);
