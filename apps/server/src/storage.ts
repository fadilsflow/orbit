import * as NodeFs from "node:fs";
import * as NodePath from "node:path";
import { DatabaseSync } from "node:sqlite";
import type { TerminalPreset, TerminalSessionStatus } from "@orbit/contracts/domain";

export interface LocalProjectRow {
  readonly id: string;
  readonly name: string;
  readonly repoPath: string;
  readonly createdAt: string;
}

export interface LocalTerminalSessionRow {
  readonly id: string;
  readonly projectId: string;
  readonly title: string;
  readonly preset: TerminalPreset;
  readonly command: string | null;
  readonly cwd: string;
  readonly worktreePath: string | null;
  readonly branch: string | null;
  readonly status: TerminalSessionStatus;
  readonly exitCode: number | null;
  readonly linkedTaskId: string | null;
  readonly createdAt: string;
  readonly updatedAt: string;
}

export interface LocalStore {
  readonly dbPath: string;
  readonly listProjects: () => ReadonlyArray<LocalProjectRow>;
  readonly upsertProject: (project: LocalProjectRow) => void;
  readonly listSessions: (projectId?: string) => ReadonlyArray<LocalTerminalSessionRow>;
  readonly upsertSession: (session: LocalTerminalSessionRow) => void;
  readonly deleteSession: (id: string) => void;
  readonly close: () => void;
}

export function openLocalStore(dbPath: string): LocalStore {
  if (dbPath !== ":memory:") {
    NodeFs.mkdirSync(NodePath.dirname(dbPath), { recursive: true });
  }

  const db = new DatabaseSync(dbPath);
  db.exec(`
    PRAGMA journal_mode = WAL;
    PRAGMA foreign_keys = ON;

    CREATE TABLE IF NOT EXISTS schema_migrations (
      version INTEGER PRIMARY KEY,
      applied_at TEXT NOT NULL
    );

    CREATE TABLE IF NOT EXISTS projects (
      id TEXT PRIMARY KEY,
      name TEXT NOT NULL,
      repo_path TEXT NOT NULL,
      created_at TEXT NOT NULL
    );

    CREATE TABLE IF NOT EXISTS terminal_sessions (
      id TEXT PRIMARY KEY,
      project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
      title TEXT NOT NULL,
      preset TEXT NOT NULL,
      command TEXT,
      cwd TEXT NOT NULL,
      worktree_path TEXT,
      branch TEXT,
      status TEXT NOT NULL,
      exit_code INTEGER,
      linked_task_id TEXT,
      created_at TEXT NOT NULL,
      updated_at TEXT NOT NULL
    );

    CREATE INDEX IF NOT EXISTS idx_terminal_sessions_project_updated
      ON terminal_sessions(project_id, updated_at DESC);
  `);

  db.prepare("INSERT OR IGNORE INTO schema_migrations (version, applied_at) VALUES (?, ?)").run(
    1,
    new Date().toISOString(),
  );

  const selectProjects = db.prepare(
    "SELECT id, name, repo_path AS repoPath, created_at AS createdAt FROM projects ORDER BY created_at DESC",
  );
  const insertProject = db.prepare(`
    INSERT INTO projects (id, name, repo_path, created_at)
    VALUES (?, ?, ?, ?)
    ON CONFLICT(id) DO UPDATE SET name = excluded.name, repo_path = excluded.repo_path
  `);

  const selectAllSessions = db.prepare(`
    SELECT
      id,
      project_id AS projectId,
      title,
      preset,
      command,
      cwd,
      worktree_path AS worktreePath,
      branch,
      status,
      exit_code AS exitCode,
      linked_task_id AS linkedTaskId,
      created_at AS createdAt,
      updated_at AS updatedAt
    FROM terminal_sessions
    ORDER BY updated_at DESC
  `);
  const selectProjectSessions = db.prepare(`
    SELECT
      id,
      project_id AS projectId,
      title,
      preset,
      command,
      cwd,
      worktree_path AS worktreePath,
      branch,
      status,
      exit_code AS exitCode,
      linked_task_id AS linkedTaskId,
      created_at AS createdAt,
      updated_at AS updatedAt
    FROM terminal_sessions
    WHERE project_id = ?
    ORDER BY updated_at DESC
  `);
  const insertSession = db.prepare(`
    INSERT INTO terminal_sessions (
      id, project_id, title, preset, command, cwd, worktree_path, branch,
      status, exit_code, linked_task_id, created_at, updated_at
    )
    VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
    ON CONFLICT(id) DO UPDATE SET
      title = excluded.title,
      status = excluded.status,
      exit_code = excluded.exit_code,
      linked_task_id = excluded.linked_task_id,
      updated_at = excluded.updated_at
  `);
  const removeSession = db.prepare("DELETE FROM terminal_sessions WHERE id = ?");

  return {
    dbPath,
    listProjects: () => selectProjects.all() as unknown as ReadonlyArray<LocalProjectRow>,
    upsertProject: (project) => {
      insertProject.run(project.id, project.name, project.repoPath, project.createdAt);
    },
    listSessions: (projectId) =>
      (projectId
        ? selectProjectSessions.all(projectId)
        : selectAllSessions.all()) as unknown as ReadonlyArray<LocalTerminalSessionRow>,
    upsertSession: (session) => {
      insertSession.run(
        session.id,
        session.projectId,
        session.title,
        session.preset,
        session.command,
        session.cwd,
        session.worktreePath,
        session.branch,
        session.status,
        session.exitCode,
        session.linkedTaskId,
        session.createdAt,
        session.updatedAt,
      );
    },
    deleteSession: (id) => {
      removeSession.run(id);
    },
    close: () => {
      db.close();
    },
  };
}
