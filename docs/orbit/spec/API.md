# Communication contracts

All wire payloads are defined with **Effect `Schema`** in `packages/contracts` (`@orbit/contracts`).

## Local ADE Server (`apps/server`, default `127.0.0.1:4170`)

- **Current Phase 00 endpoints:** `GET /api/health` (`HealthResponse`), `GET /api/projects`.
- **Phase 01 migration to `effect/http` + `effect/rpc` (WebSocket):**
  - Project & repository management, Git status/diff/worktree operations.
  - Provider detection, structured session lifecycle (`start / resume / send / approve / interrupt / stop`), event stream replay.
  - Terminal frames (`input / output / resize / ack / exit`) with sequence numbers and bounded buffering.
  - Preferences, notes, next action, and sync outbox status.
- In dev, `apps/web` calls `/api/*` via Vite's single-origin proxy (never bake localhost origins into production builds).

## Central Control Plane API (`apps/api`, default `127.0.0.1:4180`)

- **Current Phase 00 endpoints:** `GET /api/health` (`HealthResponse`), `GET /api/rbac/check` (fail-closed `hasPermission`).
- **Phase 02–03 REST (`/api/v1/*`, `effect/http` + OpenAPI via `@effect/openapi-generator` if needed):**
  - Auth (`/api/auth/*`): web secure cookies; desktop system browser + PKCE/state + single-use code exchange + revocation.
  - `/me`, `/workspaces/:id/{members,invitations,roles,settings,audit-logs}`
  - `/projects/:id/{members,repositories,environments,milestones,overview,activity,context,notes,decisions,blockers,updates,readiness,deployments,health,incidents}`
  - `/tasks/:id/{move,reorder,checklist,comments,sessions,dependencies}`
  - `/devices/register`, `/runtime-hosts/register`, `/runtime-hosts/:id/heartbeat`, `/agent-sessions/:id/summaries`
  - `/sync/events`, `/sync/changes` (max 100 events/batch, per-event `accepted | duplicate | rejected` receipt)
  - `/readiness/templates`, `/readiness/items/:id/{evidence,reviews}`
  - `/dashboard/{overview,portfolio,workload,blockers,activity}`
  - `/files/upload-intent`, `/files/:id/{complete,download-url}` (presigned private object URLs)
  - `/notifications`, `/health`, `/health/ready`
- Cursor pagination, optimistic `version` conflict checks, idempotency keys for retryable mutations, RFC 9457 structured error responses with trace IDs (no secrets).

## Realtime WebSocket (`apps/api` `WS /api/v1/realtime`)

- Authenticated subscriptions with no tokens in URL.
- Envelope: `{ id, version, type, workspaceId, projectId, resourceId, cursor, occurredAt, payload }`.
- Heartbeat 30s, reconnect jitter, replay by cursor or REST refetch, deduplicate by event ID, reauthorize on revocation.

## Standard error codes

- **Central API:** `validation`, `unauthenticated`, `forbidden`, `not_found`, `version_conflict`, `rate_limited`, `internal`, `unavailable`.
- **Local runtime:** `provider_missing`, `provider_auth`, `provider_limit`, `pty_spawn`, `worktree_conflict`, `session_limit`, `disconnected`, `unsupported_resume`.

## Thin Electron IPC (`apps/desktop`)

- Keep IPC strictly minimal (native folder picker, reveal in file manager, window controls, OS secure credential storage, local server lifecycle). Typed allowlist, validate sender and payload; no raw `ipcRenderer` exposure.
