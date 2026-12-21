# Implementation backlog

Unchecked tasks are unverified. Proceed one phase at a time. Each phase requires actual tests, documented limitations and working deliverable before advancing. Target 6 weeks aggressive; 180h base +20% =216h, 7.2 weeks at 30h/week; research data collection excluded.

## Phase 00 Technical spike

- [x] 00-01 Electron React build
- [x] 00-02 node-pty interactive shell
- [x] 00-03 xterm I/O resize
- [x] 00-04 SQLite native persistence
- [x] 00-05 Codex real structured session
- [ ] 00-06 Claude real structured session
- [x] 00-07 runtime process isolation
- [x] 00-08 native production packaging

## Phase 01 Foundation

- [x] 01-01 Bun monorepo
- [x] 01-02 TypeScript Biome checks
- [x] 01-03 shared contracts
- [x] 01-04 design tokens
- [x] 01-04a Read official shadcn docs; configure shared UI package, components.json, aliases, exports and Tailwind v4 source discovery
- [x] 01-04b Configure official shadcn skills/MCP where supported; document unsupported environments
- [x] 01-04c Install and compose official primitives for shell, navigation, panels, forms and feedback; verify Electron and browser builds
- [x] 01-04d Validate theme, keyboard/focus, accessibility and prototype fidelity
- [x] 01-05 app shell
- [x] 01-06 project navigation
- [x] 01-07 settings shell
- [x] 01-08 typed IPC
- [x] 01-09 SQLite migrations

## Phase 02 Core ADE

- [x] 02-01 local projects
- [x] 02-02 repository detection
- [x] 02-03 terminal manager
- [x] 02-04 tabs and splits
- [x] 02-05 provider registry
- [x] 02-06 Codex adapter
- [ ] 02-07 Claude adapter
- [x] 02-08 generic CLI
- [x] 02-09 structured chat
- [x] 02-10 session lifecycle
- [x] 02-11 parallel sessions
- [x] 02-12 history
- [x] 02-13 approvals
- [x] 02-14 Git status and diff
- [x] 02-15 worktrees
- [x] 02-16 notes and next action
- [x] 02-17 reconnect and resume
- [x] 02-18 provider settings

## Phase 03 Connected workspace

- [ ] 03-01 Hono API
- [ ] 03-02 PostgreSQL migrations
- [ ] 03-03 Better Auth
- [ ] 03-04 desktop login
- [ ] 03-05 workspace members
- [ ] 03-06 RBAC
- [ ] 03-07 project policies
- [ ] 03-08 central project mapping
- [ ] 03-09 task API
- [ ] 03-10 list and Kanban
- [ ] 03-11 checklist and assignment
- [ ] 03-12 session-task links
- [ ] 03-13 devices
- [ ] 03-14 outbox
- [ ] 03-15 idempotent ingestion
- [ ] 03-16 WebSocket

## Phase 04 Management

- [ ] 04-01 web app
- [ ] 04-02 portfolio
- [ ] 04-03 project overview
- [ ] 04-04 reported progress
- [ ] 04-05 blockers
- [ ] 04-06 shared notes and decisions
- [ ] 04-07 workload
- [ ] 04-08 activity
- [ ] 04-09 readiness templates
- [ ] 04-10 evidence upload
- [ ] 04-11 review
- [ ] 04-12 deployment registry
- [ ] 04-13 health monitoring
- [ ] 04-14 audit
- [ ] 04-15 administration

## Phase 05 Hardening

- [ ] 05-01 E2E
- [ ] 05-01a UI design-system audit: duplicate primitives, theme, accessibility, responsive layouts and prototype fidelity
- [ ] 05-02 tenant isolation
- [ ] 05-03 Electron audit
- [ ] 05-04 credential verification
- [ ] 05-05 runtime recovery
- [ ] 05-06 offline sync
- [ ] 05-07 benchmarks
- [ ] 05-08 memory leaks
- [ ] 05-09 packaging
- [ ] 05-10 VPS deployment
- [ ] 05-11 backup restore
- [ ] 05-12 user guide

## Phase 06 Research release

- [ ] 06-01 methodology approval
- [ ] 06-02 baseline
- [ ] 06-03 equivalent repositories
- [ ] 06-04 instruments
- [ ] 06-05 pilot
- [ ] 06-06 fix findings
- [ ] 06-07 freeze release
- [ ] 06-08 collect data
- [ ] 06-09 analyze
- [ ] 06-10 archive evidence
