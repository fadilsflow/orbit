# Orbit architecture

## Native ADE

`apps/ade` is the Apple Silicon desktop application. Rune renders the UI and terminal grid, with Anomaly's `anomaly-rune-ui` layer supplying the shared theme, settings shell, shortcuts, permissions, modals, palette, and menus. A Rust workspace worker owns local SQLite, system PTYs, Git operations, Tasks, and Agent Sessions. The UI sends typed requests to the worker and applies its updates on the Rune UI thread.

The session sidebar, Tasks, and history share one persisted session record. Project and worktree scopes persist their own terminal layouts. Official CLIs manage their own conversations, and Orbit records the provider IDs needed for exact resume.

## Central Control Plane

`apps/api` serves health and permission checks. `packages/contracts` supplies Effect Schema models, project metrics, and the fail-closed RBAC registry. Workspace authentication, PostgreSQL, and the React management client are planned.

The local ADE owns private prompts, code, and terminal output. The planned sync outbox sends only allowlisted metadata to the central API. The Control Center owns shared workspaces, central policy, readiness reviews, and audit records.
