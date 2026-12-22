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

- [x] Serve the local ADE over Effect HTTP and scoped WebSockets with typed frame validation and loopback origin checks.
- [x] Run real `node-pty` sessions with 12 ms batching, bounded scrollback, sequence acknowledgements, resize, and POSIX process-group cleanup.
- [x] Register local projects, detect Git state, and create or safely remove validated worktrees.
- [x] Render terminal output directly in xterm with fit, WebGL fallback, links, search, serialization, and Unicode 11.
- [x] Manage projects, worktrees, and sessions from a searchable, filterable sidebar with keyboard navigation and context menus.
- [x] Split, resize, swap, move, maximize, and restore recursive panes. Save layouts by project and worktree in SQLite, including existing layouts migrated from earlier versions.
- [x] Open shell tabs and split panes with Orca shortcuts. Edit titles inline, open pane actions by right-clicking, and drag panes within or between tabs. Verify live directory inheritance inside the registered checkout, tab switching, and layout recovery in Chromium.
- [x] Inspect staged, unstaged, and untracked changes in the Git drawer. Stage, unstage, view read-only diffs, and save local session notes, next actions, and task IDs.
- [x] Launch presets and quick commands from the command palette. Configure appearance, shortcuts, executables, and local history from Settings.
- [x] In Chromium, verify Codex and Antigravity presets, provider marks, foreground CLI detection inside a shell, and Codex's native resume picker launch. Verify Antigravity resume arguments with a unit test.
- [x] Verify sidebar Back and Forward, bracket shortcuts for terminal tabs, and isolated worktree layouts across renderer reload in Chromium.
- [x] Verify Command+R tab rename in Chromium and Electron, and collapse the pane after shell exit or EOF while retaining history.
- [x] Verify project label editing and Icon, Emoji, GitHub avatar, and Letters options in Chromium.
- [x] Verify local prompt-title hooks using provider event payloads, including manual name precedence.
- [x] Verify the first prompt titles a real Codex CLI session in Chromium from both the preset and an existing shell, without manual hook setup. Verify Antigravity registers its naming hook when launched and preserves existing hooks.
- [x] Verify Claude Code started from a shell titles its pane before a model response, and Antigravity accepts its native hook payload with stdin left open. Verify split resize and alternate-screen replay in Chromium at device pixel ratio 2.
- [x] Verify compact terminal typography and continuous block glyphs at desktop and narrow widths in Chromium. In Chromium and Electron, add a fourth live split, drag the divider, reload, and verify pane zoom, terminal tab zoom, and global zoom from the sidebar.
- [x] Verify agent activity indicators in Chromium with a live Codex turn and cancellation, a live Antigravity CLI receiving native hook fixtures, and Claude Code waiting for sign-in. Verify OSC activity and child-event isolation in PTY tests.
- [x] Reattach on renderer reload and replay persisted scrollback after a server restart. Restart sessions in their original worktree.
- [x] Verify the workspace in Chromium at desktop and narrow widths, including the built app. Verify Electron's isolated preload bridge.
- [x] Match the Orbit prototype's sidebar-first workspace, colors, and icons. Verify Terminal, Control Center, and Settings navigation, sidebar resizing, and the narrow layout in Chromium.

> Note: Structured agent chat UI is **deferred to a future release**, and structured provider SDK adapters (Codex App Server JSON-RPC / Claude Agent SDK) are **intentionally out of scope**. Users run official provider CLIs (`claude`, `codex`, `antigravity`, `opencode`) directly inside Orbit's PTY terminals as first-class **Agent Sessions**.

## Phase 01B — Tasks & First-Class Agent Session Integration

- [x] Reconcile planning, architecture, database, API, runtime, design system, and ADR docs with first-class Agent Sessions, optional worktrees, independent task/session lifecycles, and exact native resume.
- [x] Add pure `@orbit/contracts` schemas for Tasks, custom workflow states, checklists, notes, activity, provider capabilities, and first-class Agent Session fields.
- [x] Add additive SQLite migration (v10) preserving existing projects, sessions, layouts, snapshots, commands, and preferences.
- [x] Verify native resume and initial context injection flags per supported provider (`codex`, `claude`, `antigravity`, `opencode`); persist `native_session_id` and reject silent new-conversation fallback.
- [x] Implement REST endpoints for tasks, workflow states, checklists, notes, task-to-session launch/link/unlink, session stop/resume/archive/open, create-task-from-session, and provider capability checks.
- [x] Build the Tasks workspace UI faithfully matching `docs/orbit/RAXZA-Orbit-Tasks-v6.html` (project selector, nested filters + search left of List/Board, custom workflow states, Markdown task creation, wide two-column detail sheet, prev/next & expand, inline editing, acceptance criteria, blocker, next action, collapsible activity/notes, contextual actions, no counts/saved views/extra tabs/dashboard cards).
- [x] Integrate single-record Agent Sessions across Tasks, existing project sidebar, and session history (Start Task, New Session, Link Existing, Continue Last, Open, Resume, Rename, Stop, Unlink, Archive, History, Create Task from Session, concurrent-cwd warning, no auto-Done on exit).
- [x] Verify with `vp run check`, `vp test run`, `vp run build`, migration tests, integration tests, live HTTP checks, and headless Chromium visual comparison against `docs/orbit/RAXZA-Orbit-Tasks-v6.html`.

## Phase 02 — Central Control Plane (`@orbit/api` — 100% Effect + PostgreSQL)

- [ ] `@effect/sql-pg` connection, migrations, and repository services
- [ ] Authentication & session management (desktop PKCE/system browser + web secure cookies)
- [ ] Workspaces, members, RBAC enforcement middleware, and project policies
- [ ] Central project mapping, synced task metadata, and conflict handling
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
