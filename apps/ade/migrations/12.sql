ALTER TABLE terminal_sessions ADD COLUMN resume_pending INTEGER NOT NULL DEFAULT 0;
ALTER TABLE terminal_sessions ADD COLUMN last_cwd TEXT;
