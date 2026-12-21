import * as NodeFs from "node:fs";
import * as NodePath from "node:path";
import { DatabaseSync } from "node:sqlite";

export interface LocalProjectRow {
  readonly id: string;
  readonly name: string;
  readonly repoPath: string;
  readonly createdAt: string;
}

export interface LocalStore {
  readonly dbPath: string;
  readonly listProjects: () => ReadonlyArray<LocalProjectRow>;
  readonly upsertProject: (project: LocalProjectRow) => void;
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

    CREATE TABLE IF NOT EXISTS sessions (
      id TEXT PRIMARY KEY,
      project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
      provider TEXT NOT NULL,
      title TEXT NOT NULL,
      status TEXT NOT NULL,
      linked_task_id TEXT,
      updated_at TEXT NOT NULL
    );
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

  return {
    dbPath,
    listProjects: () => selectProjects.all() as unknown as ReadonlyArray<LocalProjectRow>,
    upsertProject: (project) => {
      insertProject.run(project.id, project.name, project.repoPath, project.createdAt);
    },
    close: () => {
      db.close();
    },
  };
}
