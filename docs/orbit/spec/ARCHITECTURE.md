# Architecture

Server-centric, lean **100% Effect TS** monorepo with strict separation between local execution and central team visibility:

- **Local ADE (`apps/server`):** runs on the developer's machine (Node + Effect 4.2 + `node:sqlite` WAL). Owns local project registration, **terminal-first `node-pty` execution**, first-class **Agent Sessions** (running official CLIs like `claude`, `codex`, `antigravity`, `opencode` with persistent provider-specific native session IDs), generic shell/custom terminal sessions, local **Tasks** (custom workflow states, checklist, blockers, notes, activity, multi-session links), optional Git status/diff/worktrees, bounded scrollback snapshots, and the future metadata-only sync outbox. Structured agent chat is deferred to a future release.
- **Desktop shell (`apps/desktop`):** thin Electron shell (`sandbox: true`, `contextIsolation: true`, `nodeIntegration: false`) hosting `apps/web` and launching/supervising the local `@orbit/server` process. No business logic or native database drivers in the renderer.
- **Web client (`apps/web`):** React 19 + Vite+ + Tailwind v4 + Base UI + TanStack Router talking to `@orbit/server` (local ADE, proxied over `/api` in dev) and `@orbit/api` (Control Center) through `packages/client-runtime` and `packages/contracts`.
- **Central Control Plane (`apps/api`):** 100% Effect HTTP/WS modular monolith (`@effect/platform-node`, `effect/http`, `@effect/sql-pg` → PostgreSQL, private S3-compatible object storage). Authoritative for users, workspaces, RBAC, shared projects, synced task metadata, readiness reviews, deployments, HTTP health checks, audit logs, and realtime events.

## Core boundaries

- **Shell/terminal vs. Agent Session:** Shell and terminal are execution interfaces; **Agent Sessions** represent persistent agent work with Orbit IDs, native provider session IDs, project/cwd, optional task association, lifecycle state, archive state, and timestamps. Tasks integrate directly with Agent Sessions, not generic shells.
- **Single source of truth for sessions:** A single Agent Session record is accessed from Tasks, the project sidebar, and session history without duplication. A task may link multiple independent Agent Sessions (including different providers), and Agent Sessions may exist without a task.
- **No worktree requirement:** Tasks and Agent Sessions operate directly in the project's working directory by default. Existing optional worktree support remains available in the ADE without being required.
- **Independent lifecycles:** Task status and Agent Session lifecycle remain independent. Exiting an agent never marks a task `Done`; concurrent live Agent Sessions on the same working directory trigger an explicit warning.
- **Exact native resume:** Opening a live session focuses its existing terminal without duplicating it; resuming uses the persisted provider-specific native session ID and never silently starts a new conversation on resume failure.
- **No central shell execution:** `apps/api` never runs agents, PTYs, or user code.
- **Privacy boundary:** private prompts, source code, and terminal outputs remain local in `apps/server`; only allowlisted metadata syncs to `apps/api` via the transactional outbox.
- **Offline resilience:** local ADE execution continues during central outages (subject to provider connectivity); shared mutations stay local drafts until reauthorized sync succeeds.
- **Single-instance simplicity:** one `apps/api` instance initially with durable event replay in PostgreSQL (no Redis, Kafka, or Kubernetes required).
