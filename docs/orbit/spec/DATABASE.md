# Data model (logical, migrations staged by phase)

## Local database (`apps/ade` with `rusqlite`, WAL + foreign keys)

- **Implemented Phase 00–01 (migrations v1–v14, additive):**
  - `schema_migrations(version, applied_at)`
  - `projects(id, name, repo_path, created_at, pinned, archived, position, appearance)`
  - `terminal_sessions(id, project_id, title, preset, command, cwd, worktree_path, branch, status, exit_code, linked_task_id, created_at, updated_at, pinned, position, notes, next_action, error, revision, resume_id, title_mode, is_agent_session, archived, last_used_at, native_session_id, native_session_source, transport)` + indexes `idx_terminal_sessions_project_updated`, `idx_terminal_sessions_linked_task`, `idx_terminal_sessions_archived` (`transport` is `terminal` or `chat`)
  - `workspace_layouts(project_id, worktree_path, data)` (serialized `Layout` with recursive `SplitLayoutNode` tabs)
  - `terminal_snapshots(session_id, sequence, data, truncated, cols, rows)` (bounded scrollback snapshot)
  - `chat_threads(session_id, data, updated_at)` (provider-agnostic folded chat transcript, cascade-deleted with its shared session record)
  - `quick_commands(id, project_id, label, command)`
  - `preferences(key, data)`
  - `local_worktrees(project_id, data)` (optional worktrees; never required for Tasks or Agent Sessions)
  - `task_counters(key, next_value)` (monotonic `ORB-N` IDs)
  - `task_workflow_states(id, name, color, symbol, position, is_default, is_closed, created_at)` (seeded with `Backlog`, `Todo`, `In progress`, `Review`, `Done` + user-defined states)
  - `tasks(id, project_id, title, description, status, priority, assignee, label, due_date, blocked, block_reason, next_action, position, created_at, updated_at)` + index `idx_tasks_project_status`
  - `task_checklist_items(id, task_id, text, done, position)`
  - `task_notes(id, task_id, text, created_at)`
  - `task_activity(id, task_id, kind, text, created_at)`
  - `native_terminal_providers(session_id, provider)`
  - `native_unread_sessions(session_id)`
- **Planned Phase 02:**
  - `sync_outbox`, `sync_cursors` (metadata-only sync with `@orbit/api`)
- Deleting a task unlinks `terminal_sessions.linked_task_id` (`SET NULL` in transaction) and never deletes Agent Sessions. Archiving a session sets `archived = 1` while retaining history and `native_session_id`.
- Credentials live strictly in OS-backed secure storage.

## Planned central database (`apps/api` — PostgreSQL via `@effect/sql-pg`)

- **Identity & Auth (Effect-managed):** `users`, `auth_sessions`, `auth_accounts`, `auth_verifications`, `workspaces`, `workspace_members`, `roles`, `permissions`, `role_permissions`, `invitations`.
- **Projects:** `projects`, `project_members`, `repositories`, `environments`, `project_milestones`.
- **Tasks:** `tasks`, `task_checklists`, `task_comments`, `labels`, `task_labels`, `task_dependencies`.
- **Session metadata (allowlisted only):** `devices`, `runtime_hosts`, `terminal_sessions_meta`, `session_tasks`, `session_events`.
- **Context:** `project_notes`, `project_decisions`, `project_blockers`, `project_updates`.
- **Readiness:** `readiness_templates`, `readiness_template_items`, `project_readiness_items`, `readiness_evidence`, `readiness_reviews`.
- **Monitoring:** `deployments`, `health_checks`, `health_check_results`, `incidents`.
- **Administration & sync:** `workspace_settings`, `user_settings`, `project_settings`, `files`, `notifications`, `activity_events`, `audit_logs`, `sync_receipts`, `realtime_events`.

## Conventions

- UUIDv7 identifiers proposed, UTC ISO timestamps, `snake_case` SQL, `camelCase` TypeScript, Effect `Schema` definitions in `packages/contracts`, forward-only versioned SQL migrations.
- **Never sync raw source code, private prompts, or terminal output/snapshots to PostgreSQL.**
