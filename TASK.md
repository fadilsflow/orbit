# Orbit Implementation Backlog (Lean 100% Effect Monorepo)

Unchecked items are unverified. Work in vertical slices; keep `vp run check`, `vp test run`, and `vp run build` green at every step.

## Phase 00 — Foundation Scaffold

- [x] Lean pnpm + Vite+ (`vp`) + `@effect/tsgo` monorepo (`apps/{server,api,web,desktop}`, `packages/{contracts,client-runtime,shared,ui}`)
- [x] Orbit icon set (`assets/{prod,dev,nightly}`, `logo.svg`, `apps/web/public/*`)
- [x] Core `@orbit/contracts` schemas, project metrics (`N/A` on zero denominator), and fail-closed RBAC registry with `@effect/vitest` tests
- [x] `@orbit/server` Effect HTTP `/api/health` + `node:sqlite` WAL store & v1 migration with test
- [x] `@orbit/api` Effect HTTP `/api/health` + fail-closed RBAC check endpoint
- [x] `@orbit/web` React 19 + Tailwind v4 + Orbit shell showing live `@orbit/server` health
- [x] `@orbit/desktop` thin secure Electron shell (`sandbox`, `contextIsolation`, no `nodeIntegration`)

## Phase 01 — Core Local ADE (`@orbit/server` + `@orbit/web`)

- [ ] Local project registry & repository detection (SQLite persistence + REST/WS RPC)
- [ ] PTY terminal manager (`node-pty` + `xterm.js` WebGL fallback + bounded buffers)
- [ ] Git status, diff (`@pierre/diffs`), file tree (`@pierre/trees`), and worktrees
- [ ] Provider registry: Codex App Server, Claude Code Agent SDK, and generic CLI/ACP
- [ ] Structured session chat, lifecycle, parallel sessions, approvals, history, reconnect/resume
- [ ] Session notes & next action

## Phase 02 — Central Control Plane (`@orbit/api` — 100% Effect + PostgreSQL)

- [ ] `@effect/sql-pg` connection, migrations, and repository services
- [ ] Authentication & session management (desktop PKCE/system browser + web secure cookies)
- [ ] Workspaces, members, RBAC enforcement middleware, and project policies
- [ ] Central project mapping, tasks (list/Kanban with `@dnd-kit`, checklist, assignment, deadline)
- [ ] Session-task links & transactional metadata-only outbox sync from `@orbit/server`
- [ ] WebSocket live updates

## Phase 03 — Management Control Center (`@orbit/web`)

- [ ] Portfolio & project overview (reported progress, completed-task ratio, verified readiness ratio)
- [ ] Blockers, shared notes & decisions (`@tiptap/react`)
- [ ] Readiness templates, evidence upload, and review workflow
- [ ] Deployment registry & basic HTTP health monitoring (with SSRF guard)
- [ ] Audit log & workspace administration

## Phase 04 — Hardening & Research Release

- [ ] E2E tests (Playwright), Electron security audit, tenant isolation tests
- [ ] Offline sync recovery, memory/buffer leak audit, benchmarks
- [ ] Packaging & signing (macOS/Windows/Linux) + VPS deployment runbook
- [ ] Research evaluation protocol under `docs/orbit/research/`
