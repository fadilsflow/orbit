import * as NodeHttp from "node:http";
import type { HealthResponse, WorkspaceRole } from "@orbit/contracts/domain";
import { hasPermission } from "@orbit/contracts/permissions";
import { parsePort } from "@orbit/shared/env";

const host = process.env.ORBIT_API_HOST ?? "127.0.0.1";
const port = parsePort(process.env.ORBIT_API_PORT, 4180);

const server = NodeHttp.createServer((req, res) => {
  const url = new URL(req.url ?? "/", `http://${host}:${port}`);

  if (req.method === "GET" && url.pathname === "/api/health") {
    const payload: HealthResponse = {
      service: "orbit-api",
      status: "ok",
      version: "0.1.0",
      timestamp: new Date().toISOString(),
    };
    res.writeHead(200, { "content-type": "application/json" });
    res.end(JSON.stringify(payload));
    return;
  }

  if (req.method === "GET" && url.pathname === "/api/rbac/check") {
    const role = (url.searchParams.get("role") ?? undefined) as WorkspaceRole | undefined;
    const permission = url.searchParams.get("permission") ?? "";
    const allowed = hasPermission(role, permission);
    res.writeHead(allowed ? 200 : 403, { "content-type": "application/json" });
    res.end(JSON.stringify({ allowed, role: role ?? null, permission }));
    return;
  }

  res.writeHead(404, { "content-type": "application/json" });
  res.end(JSON.stringify({ error: "Not found" }));
});

const shutdown = () => {
  server.close(() => {
    process.exit(0);
  });
};

process.on("SIGINT", shutdown);
process.on("SIGTERM", shutdown);

server.listen(port, host, () => {
  process.stdout.write(`orbit-api listening on http://${host}:${port}\n`);
});
