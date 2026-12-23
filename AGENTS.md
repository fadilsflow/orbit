# Orbit Agent Instructions

- Read `TASK.md` and `docs/orbit/spec/PRODUCT_SCOPE.md` / `SECURITY.md` before coding.
- **Stack:** Native macOS ADE in Rust and Rune with local SQLite and system PTYs. The central workspace uses Vite+, the pnpm catalog, Effect 4.2, and the Effect type checker. PostgreSQL and a React 19 management client are planned for the Control Center.
- **Boundaries:** Keep `packages/contracts` pure (Effect `Schema`, metrics, RBAC registry). Orbit ADE is **terminal-first**. Run official CLIs inside PTYs with Rune's terminal grid. Custom Chat UI and structured provider SDK adapters are out of scope. Private prompts, source code, and terminal output remain local; only allowlisted metadata may sync to `apps/api`. Fail closed on every permission check (`unknown` / missing scope → deny).
- **Security:** Never bake localhost origins into production web builds. Use a same-origin `/api` proxy for web development.
- **Quality:** No production mocks, fake success, swallowed errors, or hardcoded credentials. Use inferred types over annotations, avoid `any`, keep modules small and focused.
- **Verification:** Run `vp run check`, `vp test run`, and `vp run build` after changes. For Rust changes also run Cargo format, Clippy, and tests. Report exact results.
- **Reference:** `pingdotgg/t3code` is an external architectural and UX reference (`fadilsflow/t3code-baseline`). Do not import unused modules such as mobile, marketing, relay, Clerk, or gt-i18n.
