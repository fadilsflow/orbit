# Orbit Implementation Backlog (Terminal-First ADE + Control Center)

Unchecked items are unverified. Work in vertical slices; keep `vp run check`, `vp test run`, and `vp run build` green at every step.

## Phase 00 — Foundation Scaffold

- [x] Lean pnpm + Vite+ (`vp`) + `@effect/tsgo` monorepo (`apps/{server,api,web,desktop}`, `packages/{contracts,client-runtime,shared,ui}`)
- [x] Orbit icon set (`assets/{prod,dev,nightly}`, `logo.svg`, `apps/web/public/*`)
- [x] Terminal-first `@orbit/contracts` schemas (`Project`, `TerminalSession`, `SplitLayoutNode`, `TerminalClientFrame`/`TerminalServerFrame`), project metrics (`N/A` on zero denominator), and fail-closed RBAC registry with tests
- [x] `@orbit/server` HTTP `/api/health` + `node:sqlite` WAL store (`projects`, `terminal_sessions`) with test
- [x] `@orbit/api` HTTP `/api/health` + fail-closed RBAC check endpoint
- [x] `@orbit/web` React 19 + Tailwind v4 + Orbit shell showing live `@orbit/server` health
- [x] `@orbit/desktop` thin secure Electron shell (`sandbox`, `contextIsolation`, no `nodeIntegration`)

## Phase 01 — Terminal-First ADE (Orca-Style Workspace)

- [ ] Migrate `@orbit/server` to `effect/http` + WebSocket terminal streaming (`TerminalClientFrame` / `TerminalServerFrame`)
- [ ] `node-pty` Terminal Manager with `Scope` cleanup, bounded output buffers, replay snapshot, ack backpressure, resize, and graceful exit handling
- [ ] Local project registry CRUD + Git branch/worktree detection & creation
- [ ] `@xterm/xterm` + addons (`fit`, `webgl`, `web-links`, `search`, `serialize`, `unicode11`) in `@orbit/web` (outside React state)
- [ ] Orca-style **Projects → Sessions sidebar** (collapsible projects, live status dots, create session with presets `shell` / `claude` / `codex` / `opencode` / `custom`, rename, close, search/filter, linked task badge)
- [ ] Orca-style **Split Terminal panes** (recursive `SplitLayoutNode`, Split Right / Split Down, pointer-drag divider resize, focus navigation, maximize/restore pane, close pane, drag-to-reorder/split, persisted layout per project)
- [ ] Git status & diff panel (`@pierre/diffs` + `@pierre/trees`) + session notes & next action
- [ ] Terminal scrollback persistence across restart & live reconnect on renderer reload

> Note: Custom Chat UI and structured provider SDK adapters (Codex App Server JSON-RPC / Claude Agent SDK) are **intentionally removed from scope**. Users run official provider CLIs (`claude`, `codex`, `opencode`, etc.) directly inside Orbit's PTY terminals.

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
