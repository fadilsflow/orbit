ALTER TABLE projects ADD COLUMN appearance TEXT;
ALTER TABLE terminal_sessions ADD COLUMN title_mode TEXT NOT NULL DEFAULT 'manual';
