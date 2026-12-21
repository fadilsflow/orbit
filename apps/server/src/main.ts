import * as NodeHttp from "node:http";
import * as NodeOs from "node:os";
import * as NodePath from "node:path";
import type { HealthResponse } from "@orbit/contracts/domain";
import { parsePort } from "@orbit/shared/env";

import { openLocalStore } from "./storage.ts";

const host = process.env.ORBIT_SERVER_HOST ?? "127.0.0.1";
const port = parsePort(process.env.ORBIT_SERVER_PORT, 4170);
const dataDir = process.env.ORBIT_HOME ?? NodePath.join(NodeOs.homedir(), ".orbit");
const dbPath = NodePath.join(dataDir, "local.sqlite");

const store = openLocalStore(dbPath);

const server = NodeHttp.createServer((req, res) => {
  const url = new URL(req.url ?? "/", `http://${host}:${port}`);

  if (req.method === "GET" && url.pathname === "/api/health") {
    const payload: HealthResponse = {
      service: "orbit-server",
      status: "ok",
      version: "0.1.0",
      timestamp: new Date().toISOString(),
    };
    res.writeHead(200, { "content-type": "application/json" });
    res.end(JSON.stringify(payload));
    return;
  }

  if (req.method === "GET" && url.pathname === "/api/projects") {
    res.writeHead(200, { "content-type": "application/json" });
    res.end(JSON.stringify({ projects: store.listProjects() }));
    return;
  }

  res.writeHead(404, { "content-type": "application/json" });
  res.end(JSON.stringify({ error: "Not found" }));
});

const shutdown = () => {
  server.close(() => {
    store.close();
    process.exit(0);
  });
};

process.on("SIGINT", shutdown);
process.on("SIGTERM", shutdown);

server.listen(port, host, () => {
  process.stdout.write(`orbit-server listening on http://${host}:${port} (db: ${dbPath})\n`);
});
