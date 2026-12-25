# Orbit Agent Instructions

- Read `TASK.md` and `docs/orbit/spec/PRODUCT_SCOPE.md` / `SECURITY.md` before coding.
- **Stack:** Native macOS ADE in Rust and Rune with local SQLite and system PTYs. The central workspace uses Vite+, the pnpm catalog, Effect 4.2, and the Effect type checker. PostgreSQL and a React 19 management client are planned for the Control Center.
- **Boundaries:** Keep `packages/contracts` pure (Effect `Schema`, metrics, RBAC registry). Orbit ADE is **terminal-first** with a native **Agent Chat** surface. Official CLIs run inside PTYs with Rune's terminal grid; Agent Chat speaks the provider-agnostic **Agent Client Protocol (ACP)** over stdio so Codex, Claude Code, Antigravity, and OpenCode share one transcript and lifecycle. Do not add per-provider structured SDK chat parsers or embed custom chat UI inside terminal panes. Private prompts, source code, chat transcripts, and terminal output remain local; only allowlisted metadata may sync to `apps/api`. Fail closed on every permission check (`unknown` / missing scope → deny).
- **Security:** Never bake localhost origins into production web builds. Use a same-origin `/api` proxy for web development.
- **Quality:** No production mocks, fake success, swallowed errors, or hardcoded credentials. Use inferred types over annotations, avoid `any`, keep modules small and focused.
- **Verification:** Run `vp run check`, `vp test run`, and `vp run build` after changes. For Rust changes also run Cargo format, Clippy, and tests. Report exact results.
- **Reference:** `pingdotgg/t3code` is an external architectural and UX reference (`fadilsflow/t3code-baseline`). Do not import unused modules such as mobile, marketing, relay, Clerk, or gt-i18n.
