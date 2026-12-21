# Data model (logical, migrations pending)

Central domains:

- Identity: users, auth_sessions, accounts, verifications (actual Better Auth schema authoritative), workspaces, workspace_members, roles, permissions, role_permissions, invitations.
- Projects: projects, project_members, repositories, environments, project_milestones.
- Tasks: tasks, task_checklists, task_comments, labels, task_labels, task_dependencies.
- Runtime: devices, runtime_hosts, agent_sessions, session_tasks, session_summaries, session_events.
- Context: project_notes, project_decisions, project_blockers, project_updates, context_snapshots.
- Readiness: readiness_templates, readiness_template_items, project_readiness_items, readiness_evidence, readiness_reviews.
- Monitoring: deployments, health_checks, health_check_results, incidents.
- Administration: workspace_settings, user_settings, project_settings, files, notifications, activity_events, audit_logs, sync_receipts, realtime_events.
  Relationships: workspace 1:N projects/members/roles; project 1:N repositories/tasks/sessions/readiness items/environments; task N:M sessions and labels; readiness item 1:N evidence/reviews; environment 1:N checks/deployments; check 1:N results. Enforce tenant-consistent foreign keys and unique memberships. Task fields project_id, milestone_id, identifier, title, description, status, priority, assignee_id, due_at, position, created_by, version. Status backlog/todo/in_progress/review/done; blockers separate. Readiness missing/needs_review/verified/not_applicable; evidence changes invalidate review as appropriate. Session metadata includes owner, host, project, repository, provider, branch, status, timestamps. Local tables: local_projects, local_repositories, local_worktrees, local_sessions, local_messages, local_agent_events, local_terminal_sessions, local_terminal_logs (metadata), local_provider_configs, local_preferences, local_drafts, sync_outbox, sync_cursors. Logs in filesystem with retention; credentials OS-backed only. UUIDv7 proposed except auth framework IDs; UTC timestamps, snake_case SQL, camelCase TS, SQLite WAL/FKs, versioned migrations. Index tasks(project,status), tasks(assignee,status), sessions(project,updated_at), activity(workspace,occurred_at); unique event ID and session sequence. Transactional local state/outbox; central receipt and state update atomic. Never sync raw source, private messages or terminal logs. Exact DDL and constraints are implementation deliverables.
