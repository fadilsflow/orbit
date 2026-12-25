ALTER TABLE terminal_sessions ADD COLUMN transport TEXT NOT NULL DEFAULT 'terminal';

CREATE TABLE IF NOT EXISTS chat_threads (
  session_id TEXT PRIMARY KEY REFERENCES terminal_sessions(id) ON DELETE CASCADE,
  data TEXT NOT NULL,
  updated_at TEXT NOT NULL
);
