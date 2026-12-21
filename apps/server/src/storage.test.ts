import * as NodeFs from "node:fs";
import * as NodeOs from "node:os";
import * as NodePath from "node:path";
import { describe, expect, it } from "vite-plus/test";

import { openLocalStore } from "./storage.ts";

describe("LocalStore (node:sqlite)", () => {
  it("runs migration v1 and persists projects across reopen", () => {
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
      store1.close();

      const store2 = openLocalStore(dbPath);
      const rows = store2.listProjects();
      store2.close();

      expect(rows).toHaveLength(1);
      expect(rows[0]?.name).toBe("Orbit Core");
    } finally {
      NodeFs.rmSync(tempDir, { recursive: true, force: true });
    }
  });
});
