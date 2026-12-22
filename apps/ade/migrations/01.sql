CREATE TABLE IF NOT EXISTS projects (
  id TEXT PRIMARY KEY, name TEXT NOT NULL, repo_path TEXT NOT NULL, created_at TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS terminal_sessions (
  id TEXT PRIMARY KEY, project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
  title TEXT NOT NULL, preset TEXT NOT NULL, command TEXT, cwd TEXT NOT NULL, worktree_path TEXT,
  branch TEXT, status TEXT NOT NULL, exit_code INTEGER, linked_task_id TEXT,
  created_at TEXT NOT NULL, updated_at TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_terminal_sessions_project_updated ON terminal_sessions(project_id, updated_at DESC);
