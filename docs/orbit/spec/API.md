# Communication contracts

Shared schemas are defined in `packages/contracts`. The native ADE uses in-process workspace requests.

## Central Control Plane API (`apps/api`, default `127.0.0.1:4180`)

- **Implemented Phase 00 endpoints:** `GET /api/health` (`HealthResponse`), `GET /api/rbac/check` (fail-closed `hasPermission`).
- **Planned Phase 02–03 REST (`/api/v1/*`, `effect/http`):**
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

## Planned realtime WebSocket (`apps/api` `WS /api/v1/realtime`)

- Authenticated subscriptions with no tokens in URL. Heartbeat 30s, reconnect jitter, replay by cursor, deduplicate by event ID, reauthorize on revocation.
