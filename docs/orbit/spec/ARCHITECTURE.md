# Architecture

Server-centric, lean **100% Effect TS** monorepo with strict separation between local execution and central team visibility:

- **Local ADE (`apps/server`):** runs on the developer's machine (Node + Effect 4.2 + `node:sqlite` WAL). Owns local project registration, **terminal-first `node-pty` sessions** (running user shells or official CLIs like `claude`, `codex`, `opencode`), Git status/diff/worktrees, bounded scrollback snapshots, and the transactional metadata-only outbox. No custom Chat UI or structured provider SDK adapters.
- **Desktop shell (`apps/desktop`):** thin Electron shell (`sandbox: true`, `contextIsolation: true`, `nodeIntegration: false`) hosting `apps/web` and launching/supervising the local `@orbit/server` process. No business logic or native database drivers in the renderer.
- **Web client (`apps/web`):** React 19 + Vite+ + Tailwind v4 + Base UI + TanStack Router talking to `@orbit/server` (local ADE, proxied over `/api` in dev) and `@orbit/api` (Control Center) through `packages/client-runtime` and `packages/contracts`.
- **Central Control Plane (`apps/api`):** 100% Effect HTTP/WS modular monolith (`@effect/platform-node`, `effect/http`, `@effect/sql-pg` → PostgreSQL, private S3-compatible object storage). Authoritative for users, workspaces, RBAC, shared projects, tasks/Kanban, readiness reviews, deployments, HTTP health checks, audit logs, and realtime events.

## Core boundaries

- **No central shell execution:** `apps/api` never runs agents, PTYs, or user code.
- **Privacy boundary:** private prompts, source code, and terminal outputs remain local in `apps/server`; only allowlisted metadata syncs to `apps/api` via the transactional outbox.
- **Offline resilience:** local ADE execution continues during central outages (subject to provider connectivity); shared mutations stay local drafts until reauthorized sync succeeds.
- **Single-instance simplicity:** one `apps/api` instance initially with durable event replay in PostgreSQL (no Redis, Kafka, or Kubernetes required).
