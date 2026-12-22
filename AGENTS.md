# Orbit Agent Instructions

- Read `TASK.md` and `docs/orbit/spec/PRODUCT_SCOPE.md` / `SECURITY.md` before coding.
- **Stack:** Native macOS ADE in Rust and Rune with local SQLite and system PTYs. The central and web workspaces use Vite+, the pnpm catalog, Effect 4.2, the Effect type checker, PostgreSQL, and React 19. The legacy browser ADE uses `node:sqlite` and the legacy desktop launcher uses Electron.
- **Boundaries:** Keep `packages/contracts` pure (Effect `Schema`, metrics, RBAC registry). Orbit ADE is **terminal-first** (no custom Chat UI or structured provider SDK adapters; run official CLIs inside PTYs with Rune’s terminal grid in the native ADE and xterm in the legacy browser ADE). Private prompts, source code, and terminal output remain local; only allowlisted metadata syncs to `apps/api`. Fail closed on every permission check (`unknown` / missing scope → deny).
- **Security:** Electron `sandbox: true`, `contextIsolation: true`, `nodeIntegration: false`. Never bake localhost origins into `apps/web` builds; Vite proxies `/api` in dev.
- **Quality:** No production mocks, fake success, swallowed errors, or hardcoded credentials. Use inferred types over annotations, avoid `any`, keep modules small and focused.
- **Verification:** Run `vp run check`, `vp test run`, and `vp run build` after changes. For Rust changes also run Cargo format, Clippy, and tests. Report exact results.
- **Reference:** `pingdotgg/t3code` is used purely as an external architectural/UX reference (`fadilsflow/t3code-baseline`). Do not import unused bloat (`mobile`, `marketing`, `relay`, `Clerk`, `gt-i18n`).
