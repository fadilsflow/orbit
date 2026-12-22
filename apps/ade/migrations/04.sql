CREATE TABLE workspace_layouts (
  project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
  worktree_path TEXT NOT NULL, data TEXT NOT NULL,
  PRIMARY KEY(project_id, worktree_path)
);
ALTER TABLE terminal_sessions ADD COLUMN resume_id TEXT;
