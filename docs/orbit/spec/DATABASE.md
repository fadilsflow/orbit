# Data model (logical, migrations staged by phase)

## Central database (`apps/api` — PostgreSQL via `@effect/sql-pg`)

- **Identity & Auth (Effect-managed):** `users`, `auth_sessions`, `auth_accounts`, `auth_verifications`, `workspaces`, `workspace_members`, `roles`, `permissions`, `role_permissions`, `invitations`.
- **Projects:** `projects`, `project_members`, `repositories`, `environments`, `project_milestones`.
- **Tasks:** `tasks`, `task_checklists`, `task_comments`, `labels`, `task_labels`, `task_dependencies`.
- **Runtime metadata (allowlisted only):** `devices`, `runtime_hosts`, `agent_sessions`, `session_tasks`, `session_summaries`, `session_events`.
- **Context:** `project_notes`, `project_decisions`, `project_blockers`, `project_updates`, `context_snapshots`.
- **Readiness:** `readiness_templates`, `readiness_template_items`, `project_readiness_items`, `readiness_evidence`, `readiness_reviews`.
- **Monitoring:** `deployments`, `health_checks`, `health_check_results`, `incidents`.
- **Administration & sync:** `workspace_settings`, `user_settings`, `project_settings`, `files`, `notifications`, `activity_events`, `audit_logs`, `sync_receipts`, `realtime_events`.

### Key relationships & constraints

- `workspace 1:N projects / members / roles`
- `project 1:N repositories / tasks / sessions / readiness items / environments`
- `task N:M sessions` and `task N:M labels`
- `readiness item 1:N evidence / reviews`
- `environment 1:N deployments / health_checks`; `health_check 1:N results`
- Enforce tenant-consistent foreign keys and unique memberships.
- Task status: `todo | in_progress | review | done` (blockers tracked separately; backlog may be added in Phase 02).
- Readiness status: `pending | verified | failed | not_applicable` (evidence changes invalidate prior review as appropriate).
- Indexes: `tasks(project_id, status)`, `tasks(assignee_id, status)`, `agent_sessions(project_id, updated_at)`, `activity_events(workspace_id, occurred_at)`, unique `(event_id)` and `(session_id, sequence)`.
- Central receipt and state updates run inside atomic PostgreSQL transactions.

## Local database (`apps/server` — Node `node:sqlite`, WAL + foreign keys)

- **Implemented in Phase 00 (migration v1):** `schema_migrations`, `projects`, `sessions`.
- **Planned in Phase 01–02:** `local_repositories`, `local_worktrees`, `local_messages`, `local_agent_events`, `local_terminal_sessions`, `local_terminal_logs` (metadata + bounded transcripts), `local_provider_configs`, `local_preferences`, `local_drafts`, `sync_outbox`, `sync_cursors`.
- Transactional local state + outbox writes; credentials stored only in OS-backed secure storage.

## Conventions

- UUIDv7 identifiers proposed, UTC ISO timestamps, `snake_case` SQL, `camelCase` TypeScript, Effect `Schema` definitions in `packages/contracts`, versioned forward-only SQL migrations.
- **Never sync raw source code, private prompts, or terminal logs to PostgreSQL.**
