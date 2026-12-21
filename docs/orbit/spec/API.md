# Communication contracts

All wire payloads are defined with **Effect `Schema`** in `packages/contracts` (`@orbit/contracts`).

## Local ADE Server (`apps/server`, default `127.0.0.1:4170`)

- **Implemented Phase 00 endpoints:** `GET /api/health` (`HealthResponse`), `GET /api/projects`.
- **Phase 01 REST endpoints (`effect/http`):**
  - `GET /api/projects`, `POST /api/projects` (`CreateProjectRequest`), `DELETE /api/projects/:id`
  - `GET /api/projects/:id/sessions`, `GET /api/sessions`
  - `POST /api/sessions` (`CreateTerminalSessionRequest` → `TerminalSession`)
  - `PATCH /api/sessions/:id` (`UpdateTerminalSessionRequest` → `TerminalSession`)
  - `POST /api/sessions/:id/restart`, `DELETE /api/sessions/:id`
  - `GET /api/projects/:id/layout`, `PUT /api/projects/:id/layout` (`SplitLayoutNode | null`)
  - Git status/diff/worktree endpoints (`GET /api/projects/:id/git`, `POST /api/projects/:id/worktrees`)
- **Phase 01 WebSocket (`WS /api/ws/terminals`):**
  - Client → server frames: `TerminalClientFrame` (`input`, `resize`, `ack`, `attach`, `detach`).
  - Server → client frames: `TerminalServerFrame` (`output`, `snapshot`, `status`, `error`).
  - No raw unvalidated JSON; decode every frame with Effect `Schema`.
- In dev, `apps/web` calls `/api/*` via Vite's single-origin proxy (never bake localhost origins into production builds).

## Central Control Plane API (`apps/api`, default `127.0.0.1:4180`)

- **Implemented Phase 00 endpoints:** `GET /api/health` (`HealthResponse`), `GET /api/rbac/check` (fail-closed `hasPermission`).
- **Phase 02–03 REST (`/api/v1/*`, `effect/http`):**
  - Auth (`/api/auth/*`): web secure cookies; desktop system browser + PKCE/state + single-use code exchange + revocation.
  - `/me`, `/workspaces/:id/{members,invitations,roles,settings,audit-logs}`
  - `/projects/:id/{members,repositories,environments,milestones,overview,activity,context,notes,decisions,blockers,updates,readiness,deployments,health,incidents}`
  - `/tasks/:id/{move,reorder,checklist,comments,sessions,dependencies}`
  - `/devices/register`, `/runtime-hosts/register`, `/runtime-hosts/:id/heartbeat`, `/terminal-sessions/:id/metadata`
  - `/sync/events`, `/sync/changes` (max 100 events/batch, per-event `accepted | duplicate | rejected` receipt; **metadata only**)
  - `/readiness/templates`, `/readiness/items/:id/{evidence,reviews}`
  - `/dashboard/{overview,portfolio,workload,blockers,activity}`
  - `/files/upload-intent`, `/files/:id/{complete,download-url}`
  - `/notifications`, `/health`, `/health/ready`
- Cursor pagination, optimistic `version` conflict checks, idempotency keys, RFC 9457 error responses with trace IDs (no secrets).

## Realtime WebSocket (`apps/api` `WS /api/v1/realtime`)

- Authenticated subscriptions with no tokens in URL. Heartbeat 30s, reconnect jitter, replay by cursor, deduplicate by event ID, reauthorize on revocation.

## Thin Electron IPC (`apps/desktop`)

- Minimal typed allowlist only: native folder picker, reveal in file manager, window controls, OS secure credential storage, local server lifecycle. Validate sender and payload; no raw `ipcRenderer` exposure.
