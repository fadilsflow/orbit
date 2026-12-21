# Data model (logical, migrations staged by phase)

## Local database (`apps/server` — Node `node:sqlite`, WAL + foreign keys)

- **Implemented Phase 00 (migration v1):**
  - `schema_migrations(version, applied_at)`
  - `projects(id, name, repo_path, created_at)`
  - `terminal_sessions(id, project_id, title, preset, command, cwd, worktree_path, branch, status, exit_code, linked_task_id, created_at, updated_at)` + index `idx_terminal_sessions_project_updated`
- **Planned Phase 01–02:**
  - `project_layouts(project_id, layout_json, updated_at)` (serialized `SplitLayoutNode`)
  - `terminal_snapshots(session_id, sequence, data, truncated, updated_at)` (bounded scrollback snapshot)
  - `local_worktrees(id, project_id, path, branch, created_at)`
  - `preferences`, `sync_outbox`, `sync_cursors`
- Credentials live strictly in OS-backed secure storage.

## Central database (`apps/api` — PostgreSQL via `@effect/sql-pg`)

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
