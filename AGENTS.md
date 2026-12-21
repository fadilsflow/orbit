# Orbit Agent Instructions

- Read `TASK.md` and `docs/orbit/spec/PRODUCT_SCOPE.md` / `SECURITY.md` before coding.
- **Stack:** Lean 100% Effect TS monorepo — **Vite+ (`vp`)**, **`pnpm` catalog**, **Effect 4.2**, **`@effect/tsgo`**, **Node `node:sqlite`** (local ADE), **`@effect/sql-pg`** (central API), **React 19 + Tailwind v4 + Base UI + TanStack Router**, **Electron** (thin shell).
- **Boundaries:** Keep `packages/contracts` pure (Effect `Schema`, metrics, RBAC registry). Orbit ADE is **terminal-first** (no custom Chat UI or structured provider SDK adapters; run official CLIs inside `node-pty` + `@xterm/xterm`). Private prompts, source code, and terminal output remain local; only allowlisted metadata syncs to `apps/api`. Fail closed on every permission check (`unknown` / missing scope → deny).
- **Security:** Electron `sandbox: true`, `contextIsolation: true`, `nodeIntegration: false`. Never bake localhost origins into `apps/web` builds; Vite proxies `/api` in dev.
- **Quality:** No production mocks, fake success, swallowed errors, or hardcoded credentials. Use inferred types over annotations, avoid `any`, keep modules small and focused.
- **Verification:** Run `vp run check`, `vp test run`, and `vp run build` after changes; report exact results.
- **Reference:** `pingdotgg/t3code` is used purely as an external architectural/UX reference (`fadilsflow/t3code-baseline`). Do not import unused bloat (`mobile`, `marketing`, `relay`, `Clerk`, `gt-i18n`).
