import * as NodeFs from "node:fs";
import * as NodeOs from "node:os";
import * as NodePath from "node:path";
import { describe, expect, it } from "vite-plus/test";

import { openLocalStore } from "./storage.ts";

describe("LocalStore (node:sqlite)", () => {
  it("runs migration v1 and persists projects and terminal sessions across reopen", () => {
    const tempDir = NodeFs.mkdtempSync(NodePath.join(NodeOs.tmpdir(), "orbit-server-test-"));
    const dbPath = NodePath.join(tempDir, "local.sqlite");

    try {
      const store1 = openLocalStore(dbPath);
      store1.upsertProject({
        id: "proj-1",
        name: "Orbit Core",
        repoPath: "/tmp/orbit-core",
        createdAt: "2026-12-21T10:00:00.000Z",
      });
      store1.upsertSession({
        id: "sess-1",
        projectId: "proj-1",
        title: "Claude CLI",
        preset: "claude",
        command: "claude",
        cwd: "/tmp/orbit-core",
        worktreePath: null,
        branch: "main",
        status: "running",
        exitCode: null,
        linkedTaskId: null,
        createdAt: "2026-12-21T10:00:00.000Z",
        updatedAt: "2026-12-21T10:00:00.000Z",
      });
      store1.close();

      const store2 = openLocalStore(dbPath);
      const projects = store2.listProjects();
      const sessions = store2.listSessions("proj-1");
      store2.deleteSession("sess-1");
      const remaining = store2.listSessions("proj-1");
      store2.close();

      expect(projects).toHaveLength(1);
      expect(projects[0]?.name).toBe("Orbit Core");
      expect(sessions).toHaveLength(1);
      expect(sessions[0]?.preset).toBe("claude");
      expect(remaining).toHaveLength(0);
    } finally {
      NodeFs.rmSync(tempDir, { recursive: true, force: true });
    }
  });
});
