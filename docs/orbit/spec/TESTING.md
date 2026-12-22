# Verification

## Test layers

- **Unit & contract tests (`vp test run` via `vite-plus/test`):** `packages/contracts` schemas, `computeProjectMetrics` (`N/A` on zero denominator), fail-closed RBAC registry, `packages/shared` helpers, and `apps/server` `node:sqlite` migrations & persistence.
- **Integration tests (real databases & HTTP/WS):** `apps/server` Effect HTTP/WS handlers + temp `node:sqlite`, `node-pty` lifecycle tests, `apps/api` Effect HTTP handlers + real PostgreSQL (`@effect/sql-pg`), outbox/idempotency/conflict tests, SSRF guard tests.
- **E2E tests (Playwright, web & Electron):** Projects → Sessions sidebar, split terminal resize/focus/maximize/close, theme/focus/accessibility (axe), real PTY I/O/resize, Git status/diff/optional worktrees, project switching, reconnect/restore, Tasks list/Kanban/sheet/filters/multi-session links, exact native resume failure handling, tenant/project isolation, IPC & security boundary checks.
- **Live CLI smoke tests (opt-in):** running installed official CLIs (`claude`, `codex`, `opencode`) inside real PTY splits against disposable temporary directories.

## Performance targets (to measure, not yet claimed)

- Cold startup `<= 3s`
- Idle Orbit RAM `<= 350MB`, idle CPU `<= 1%`
- Terminal echo p95 `<= 30ms`, project switching p95 `<= 150ms`, reconnect `<= 2s`, near 60 FPS
- 10 concurrent sessions, 10k messages
- API read p95 `<= 100ms`, dashboard `<= 500ms`, realtime delivery `<= 500ms`

Record OS, hardware, versions, and workload separately from agent/build resource usage. Benchmark 10 launches, 10 min idle, 1000 terminal samples, 100 switches, 1/3/5/10 sessions, 1000 queued events, and 8h endurance.

## Release gate

- `vp run check`, `vp test run`, and `vp run build` pass cleanly.
- UI acceptance checked in desktop and browser builds: Base UI/shadcn components, dark/light/system themes, keyboard navigation, focus restoration, accessible labels, reduced motion, responsive management views, loading/empty/error/offline/forbidden states, and prototype fidelity.
- Critical E2E, tenant isolation, private-data exclusion, Electron security audit, and backup/restore checks verified.
- Coverage target `>= 75%` overall (higher for RBAC policies & runtime). No fabricated evidence.

> Historical Phase 00–02 pre-rework verification evidence is archived in [SPIKE_REPORT.md](./SPIKE_REPORT.md) and branch `archive/orbit-pre-t3code` (`52ef28d7`).
