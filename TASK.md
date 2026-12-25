# Orbit Implementation Backlog

Unchecked items are unverified or planned. Run `vp run check`, `vp test run`, and `vp run build` after changes, plus Cargo format, Clippy, and tests for Rust changes.

## Phase 01 — Native Rust and Rune ADE

- [x] Run official agent CLIs and shells in system PTYs. Render them with the Rune terminal grid and support split panes, terminal tabs, resizing, and retained history.
- [x] Register local projects, inspect Git status and diffs, stage and unstage changes, and manage optional worktrees.
- [x] Store projects, terminal sessions, scrollback, layouts, preferences, quick commands, and tasks in SQLite. Migrate existing installations transactionally.
- [x] Implement the unified session sidebar with flat Recents, optional project grouping, project and activity filters, lifecycle indicators, and saved view preferences. See [the sidebar reference](docs/orbit/orbit-unified-sidebar.html).
- [x] Support provider lifecycle events and local prompt-title hooks. Respect manual titles and use recorded provider IDs for exact native resume.
- [x] Build local Tasks with list and board views, configurable workflow states, Markdown descriptions, checklists, blockers, next actions, notes, and activity. See [the Tasks reference](docs/orbit/RAXZA-Orbit-Tasks-v6.html).
- [x] Implement a native provider-agnostic **Agent Chat** surface over ACP for Codex, Claude Code, Antigravity, and OpenCode, with streaming Markdown, reasoning/tool cards, plans, permissions, config/mode pickers, slash commands, saved chats, exact resume, and links to shared sessions, tasks, workspaces, and terminals.
- [x] Share one persisted Agent Session record across Tasks, the session sidebar, and history. Keep task status independent of agent exit and warn when starting concurrent agents in one checkout.
- [ ] Add session-title and project-name search to the sidebar and review it in a live Rune window at desktop and narrow widths in both themes.
- [ ] Verify authenticated turns and exact native resume against all four provider CLIs.
- [ ] Compare native Tasks and project appearance controls with the design references. Verify full-screen TUIs and native IME with representative keyboards.

## Phase 02 — Central Control Plane

- [x] Expose API health and the fail-closed RBAC registry.
- [ ] Add PostgreSQL connections, migrations, and repository services via `@effect/sql-pg`.
- [ ] Implement authentication and session management with desktop PKCE and secure web cookies.
- [ ] Implement workspaces, members, project policies, and scope checks.
- [ ] Sync allowlisted project, task, and session metadata from the native ADE through a transactional outbox. Handle conflicts and realtime updates.

## Phase 03 — Management Control Center

- [ ] Build the React management client for portfolio and project overview, reported progress, completed-task ratio, and verified readiness ratio.
- [ ] Add blockers, shared notes, decisions, readiness evidence and reviews, deployment monitoring, audit logs, and workspace administration.

## Phase 04 — Release and evaluation

- [ ] Verify tenant isolation, offline sync recovery, memory and buffer behavior, and backup restoration.
- [ ] Sign and notarize the macOS app for distribution. Verify additional targets before publishing packages for them.
- [ ] Run the [research evaluation](docs/orbit/research/EVALUATION_PLAN.md) and record measured results.
