import * as NodeFs from "node:fs";
import * as NodeOs from "node:os";
import * as NodePath from "node:path";
import { DatabaseSync } from "node:sqlite";
import { defaultPreferences } from "@orbit/contracts/ade";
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

it.each([
  { size: 14, spacing: 1.55, expected: { fontSize: 15, lineHeight: 1 } },
  { size: 18, spacing: 1.55, expected: { fontSize: 18, lineHeight: 1.55 } },
])("migrates the terminal appearance from $size px / $spacing", ({ size, spacing, expected }) => {
  const directory = NodeFs.mkdtempSync(NodePath.join(NodeOs.tmpdir(), "orbit-font-migration-"));
  const path = NodePath.join(directory, "local.sqlite");
  try {
    const initial = openLocalStore(path);
    initial.setPreferences({ ...defaultPreferences, fontSize: size, lineHeight: spacing });
    initial.close();
    const legacy = new DatabaseSync(path);
    legacy.exec("DELETE FROM schema_migrations WHERE version = 8");
    legacy.close();

    const updated = openLocalStore(path);
    try {
      expect(updated.getPreferences()).toMatchObject(expected);
    } finally {
      updated.close();
    }
  } finally {
    NodeFs.rmSync(directory, { recursive: true, force: true });
  }
});

it("upgrades a version-one database and keeps local workspace state across restarts", () => {
  const directory = NodeFs.mkdtempSync(NodePath.join(NodeOs.tmpdir(), "orbit-migrations-"));
  const path = NodePath.join(directory, "legacy.sqlite");
  try {
    const original = new DatabaseSync(path);
    original.exec(`
      CREATE TABLE schema_migrations (version INTEGER PRIMARY KEY, applied_at TEXT NOT NULL);
      INSERT INTO schema_migrations VALUES (1, '2026-12-21');
      CREATE TABLE projects (id TEXT PRIMARY KEY, name TEXT NOT NULL, repo_path TEXT NOT NULL, created_at TEXT NOT NULL);
      INSERT INTO projects VALUES ('project', 'Existing', '/tmp/repo', '2026-12-21');
      CREATE TABLE terminal_sessions (
        id TEXT PRIMARY KEY, project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        title TEXT NOT NULL, preset TEXT NOT NULL, command TEXT, cwd TEXT NOT NULL, worktree_path TEXT,
        branch TEXT, status TEXT NOT NULL, exit_code INTEGER, linked_task_id TEXT,
        created_at TEXT NOT NULL, updated_at TEXT NOT NULL
      );
      INSERT INTO terminal_sessions VALUES ('terminal', 'project', 'Existing shell', 'shell', NULL, '/tmp/repo',
        NULL, 'main', 'running', NULL, NULL, '2026-12-21', '2026-12-21');
    `);
    original.close();
    const store = openLocalStore(path);
    expect(store.getProject("project")).toMatchObject({
      name: "Existing",
      pinned: false,
      archived: false,
    });
    store.finishInterrupted();
    expect(store.getSession("terminal")).toMatchObject({
      status: "exited",
      notes: "",
      revision: 0,
    });
    const layout = {
      root: { type: "leaf", paneId: "pane", sessionId: "terminal" },
      focus: "pane",
    } as const;
    const worktrees = [
      { path: "/tmp/tree", branch: "orbit/tree", primary: false, detached: false, locked: false },
    ] as const;
    store.setLayout("project", layout);
    store.setWorktrees("project", worktrees);
    store.setSnapshot("terminal", { sequence: 42, data: "last output", truncated: true });
    store.setPreferences({ ...defaultPreferences, fontSize: 17, sidebarCollapsed: true });
    store.setCommand({
      id: "command",
      projectId: "project",
      label: "Test",
      command: "vp test run",
    });
    store.close();

    const reopened = openLocalStore(path);
    try {
      expect(reopened.getLayout("project")).toEqual(layout);
      expect(reopened.getWorktrees("project")).toEqual(worktrees);
      expect(reopened.getSnapshot("terminal")).toEqual({
        sequence: 42,
        data: "last output",
        truncated: true,
      });
      expect(reopened.getPreferences()).toMatchObject({ fontSize: 17, sidebarCollapsed: true });
      expect(reopened.listCommands()).toMatchObject([{ label: "Test" }]);
      reopened.clearExitedSnapshots();
      expect(reopened.getSnapshot("terminal")).toBeUndefined();
      reopened.deleteSession("terminal");
      expect(reopened.getLayout("project")).toEqual({ root: null, focus: null });
      reopened.deleteProject("project");
      expect(reopened.getWorktrees("project")).toEqual([]);
      expect(reopened.listCommands()).toEqual([]);
    } finally {
      reopened.close();
    }
  } finally {
    NodeFs.rmSync(directory, { recursive: true, force: true });
  }
});

it("partitions a legacy mixed workspace layout and keeps per-worktree state across reopen", () => {
  const directory = NodeFs.mkdtempSync(NodePath.join(NodeOs.tmpdir(), "orbit-layout-migration-"));
  const file = NodePath.join(directory, "local.sqlite");
  const checkout = "/tmp/checkout";
  const createdAt = "2026-12-21T10:00:00Z";
  const pane = (id: string) => ({ type: "leaf", paneId: id, sessionId: id }) as const;
  const id = "00000000-1111-2222-3333-444444444444";
  try {
    const store = openLocalStore(file);
    store.upsertProject({ id: "project", name: "Repo", repoPath: "/tmp/repo", createdAt });
    for (const [id, worktreePath] of [
      ["root", null],
      ["tree", checkout],
    ] as const) {
      store.upsertSession({
        id,
        projectId: "project",
        title: id,
        preset: "shell",
        command: null,
        cwd: worktreePath ?? "/tmp/repo",
        worktreePath,
        branch: "main",
        status: "exited",
        exitCode: 0,
        linkedTaskId: null,
        createdAt,
        updatedAt: createdAt,
      });
    }
    store.close();

    const legacy = new DatabaseSync(file);
    legacy.exec(`
      DELETE FROM schema_migrations WHERE version >= 4;
      ALTER TABLE projects DROP COLUMN appearance;
      ALTER TABLE terminal_sessions DROP COLUMN title_mode; ALTER TABLE terminal_snapshots DROP COLUMN cols; ALTER TABLE terminal_snapshots DROP COLUMN rows;
      DROP TABLE workspace_layouts;
      ALTER TABLE terminal_sessions DROP COLUMN resume_id;
      CREATE TABLE terminal_layouts (project_id TEXT PRIMARY KEY, data TEXT NOT NULL);
    `);
    legacy.prepare("INSERT INTO terminal_layouts VALUES (?, ?)").run(
      "project",
      JSON.stringify({
        root: {
          type: "split",
          splitId: "mixed",
          direction: "horizontal",
          ratio: 0.4,
          first: pane("root"),
          second: pane("tree"),
        },
        focus: "tree",
      }),
    );
    const { antigravity: _ignored, ...presets } = defaultPreferences.presets;
    legacy.prepare("INSERT INTO preferences VALUES (1, ?)").run(
      JSON.stringify({
        ...defaultPreferences,
        presets,
        shortcuts: {
          ...defaultPreferences.shortcuts,
          nextTab: "Ctrl+PageDown",
          previousTab: "Ctrl+J",
        },
      }),
    );
    legacy.close();

    const migrated = openLocalStore(file);
    try {
      expect(migrated.getPreferences()).toMatchObject({
        presets: { antigravity: { executable: "", args: [] } },
        shortcuts: { nextTab: "Mod+Shift+]", previousTab: "Ctrl+J" },
      });
      expect(migrated.getLayout("project")).toMatchObject({ root: pane("root"), focus: "root" });
      expect(migrated.getLayout("project", checkout)).toMatchObject({
        root: pane("tree"),
        focus: "tree",
      });
      migrated.upsertSession({
        ...migrated.getSession("tree")!,
        id: "resume",
        preset: "codex",
        resume: { id },
      });
      expect(migrated.getSession("resume")?.resume).toEqual({ id });
      migrated.deleteSession("tree");
      expect(migrated.getLayout("project", checkout).root).toBeNull();
      expect(migrated.getLayout("project").root).toEqual(pane("root"));
    } finally {
      migrated.close();
    }
  } finally {
    NodeFs.rmSync(directory, { recursive: true, force: true });
  }
});

it.each([{ hasResumeColumn: false }, { hasResumeColumn: true }])(
  "upgrades v4 and preserves workspace data with resume_id present=$hasResumeColumn",
  ({ hasResumeColumn }) => {
    const directory = NodeFs.mkdtempSync(NodePath.join(NodeOs.tmpdir(), "orbit-resume-migration-"));
    const path = NodePath.join(directory, "local.sqlite");
    const createdAt = "2026-12-21T10:00:00Z";
    const checkout = "/tmp/repo-branch";
    const layout = {
      root: { type: "leaf", paneId: "pane", sessionId: "session" },
      focus: "pane",
    } as const;
    const snapshot = { data: "saved output", sequence: 1, truncated: false };
    const resume = { id: "00000000-1111-2222-3333-444444444444" };
    try {
      const store = openLocalStore(path);
      try {
        store.upsertProject({ id: "project", name: "Repo", repoPath: "/tmp/repo", createdAt });
        store.upsertSession({
          id: "session",
          projectId: "project",
          title: "Codex",
          preset: "codex",
          command: null,
          cwd: checkout,
          worktreePath: checkout,
          branch: "orbit/branch",
          status: "exited",
          exitCode: 0,
          linkedTaskId: null,
          createdAt,
          updatedAt: createdAt,
          ...(hasResumeColumn ? { resume } : {}),
        });
        store.setLayout("project", layout, checkout);
        store.setSnapshot("session", snapshot);
      } finally {
        store.close();
      }

      const legacy = new DatabaseSync(path);
      try {
        legacy.exec(
          "DELETE FROM schema_migrations WHERE version >= 5; ALTER TABLE projects DROP COLUMN appearance; ALTER TABLE terminal_sessions DROP COLUMN title_mode; ALTER TABLE terminal_snapshots DROP COLUMN cols; ALTER TABLE terminal_snapshots DROP COLUMN rows;",
        );
        if (!hasResumeColumn) legacy.exec("ALTER TABLE terminal_sessions DROP COLUMN resume_id");
      } finally {
        legacy.close();
      }

      const upgraded = openLocalStore(path);
      try {
        expect(upgraded.getProject("project")?.name).toBe("Repo");
        expect(upgraded.getLayout("project", checkout)).toEqual(layout);
        expect(upgraded.getSnapshot("session")).toEqual(snapshot);
        expect(upgraded.getSession("session")).toMatchObject({
          title: "Codex",
          worktreePath: checkout,
        });
        expect(upgraded.getSession("session")?.resume).toEqual(
          hasResumeColumn ? resume : undefined,
        );
      } finally {
        upgraded.close();
      }
    } finally {
      NodeFs.rmSync(directory, { recursive: true, force: true });
    }
  },
);

it("migrates v8 shortcut preferences to include the settings binding", () => {
  const directory = NodeFs.mkdtempSync(NodePath.join(NodeOs.tmpdir(), "orbit-shortcuts-v9-"));
  const path = NodePath.join(directory, "local.sqlite");
  try {
    const store = openLocalStore(path);
    const { settings: _settings, ...previousShortcuts } = defaultPreferences.shortcuts;
    try {
      store.setPreferences({
        ...defaultPreferences,
        shortcuts: previousShortcuts,
      });
    } finally {
      store.close();
    }

    const legacy = new DatabaseSync(path);
    try {
      legacy.exec("DELETE FROM schema_migrations WHERE version >= 9");
    } finally {
      legacy.close();
    }

    const upgraded = openLocalStore(path);
    try {
      expect(upgraded.getPreferences().shortcuts).toMatchObject({
        ...previousShortcuts,
        settings: "Mod+,",
      });
    } finally {
      upgraded.close();
    }
  } finally {
    NodeFs.rmSync(directory, { recursive: true, force: true });
  }
});
