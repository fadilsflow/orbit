# Orbit architecture

## Native ADE

`apps/ade` is the Apple Silicon desktop application. Rune renders the UI and terminal grid, with Anomaly's `anomaly-rune-ui` layer supplying the shared theme, settings shell, shortcuts, permissions, modals, palette, and menus. A Rust workspace worker owns local SQLite, system PTYs, Git operations, Tasks, and Agent Sessions. The UI sends typed requests to the worker and applies its updates on the Rune UI thread.

The session sidebar, Tasks, and history share one persisted session record. Project and worktree scopes persist their own terminal layouts. Official CLIs manage their own conversations, and Orbit records the provider IDs needed for exact resume.

Agent Chat reuses that same session record with `transport = 'chat'`. A provider-agnostic ACP client in the workspace worker spawns configured ACP launchers over stdio, performs the initialize/session handshake with explicit load/resume, streams `session/update` events, and folds them into local `chat_threads` transcripts (messages, reasoning, tool cards, plans, permissions, config options, modes). The Rune **Agent Chat** view renders the transcript with provider-agnostic controls and launches terminal sessions or tasks from the same workspace and provider presets. Chat prompts, transcripts, and file access stay local and scoped to the selected checkout.

## Central Control Plane

`apps/api` serves health and permission checks. `packages/contracts` supplies Effect Schema models, project metrics, and the fail-closed RBAC registry. Workspace authentication, PostgreSQL, and the React management client are planned.

The local ADE owns private prompts, code, and terminal output. The planned sync outbox sends only allowlisted metadata to the central API. The Control Center owns shared workspaces, central policy, readiness reviews, and audit records.
