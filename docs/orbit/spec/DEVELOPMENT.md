# Repository and standards

## Workspace layout

```text
apps/
  desktop/         # @orbit/desktop — thin Electron shell (sandboxed, no nodeIntegration)
  server/          # @orbit/server — local ADE server (Effect, node:sqlite, node-pty, Git, terminal WS)
  api/             # @orbit/api — central Control Plane (Effect HTTP, @effect/sql-pg, RBAC, sync)
  web/             # @orbit/web — React 19 + Vite+ + Tailwind v4 + Base UI + TanStack Router
packages/
  contracts/       # @orbit/contracts — pure Effect Schema models, metrics, fail-closed RBAC registry
  client-runtime/  # @orbit/client-runtime — shared HTTP/WS client & Effect Schema decoders
  shared/          # @orbit/shared — small runtime utilities (subpath exports, no barrel)
  ui/              # @orbit/ui — Tailwind v4 design tokens & Base UI/shadcn primitives
assets/            # Orbit brand icons (prod, dev, nightly) & logo.svg
docs/orbit/        # Architecture specs, research plan, visual prototype, legacy backlog
```

## Boundaries & conventions

- `packages/contracts` stays pure (no React, Electron, Node fs, or DB imports).
- `packages/ui`, `packages/client-runtime`, and `apps/web` never import native modules, `node:sqlite`, or server code.
- `apps/server` never imports React or Electron.
- **Naming:** kebab-case files, PascalCase types/components, camelCase functions, `snake_case` SQL columns/tables, dot-delimited events & permissions (`resource.action`).
- **Effect style:** inferred types over redundant annotations, no `any`, `import * as Effect from "effect/Effect"`, `import * as Schema from "effect/Schema"`, explicit resource cleanup (`Scope`), typed errors (`Schema.TaggedError`), no swallowed failures.
- **State ownership:** `@orbit/server` owns processes & local SQLite history; `@orbit/api` owns central PostgreSQL resources; `packages/client-runtime` / `@effect/atom-react` own reactive client state; `xterm.js` owns high-frequency terminal output outside React state.
- **UI workflow:** keep compact desktop density guided by `docs/orbit/reference-prototype.html`; reuse semantic tokens from `packages/ui/src/styles.css`; cover loading, empty, error, offline, and forbidden states.
- **Never bake localhost origins** into `apps/web` builds; Vite proxies `/api` in dev.

## Commands

| Command                     | Purpose                                                            |
| --------------------------- | ------------------------------------------------------------------ |
| `vp i`                      | Install workspace dependencies (`pnpm` catalog)                    |
| `vp run dev:server`         | Start local ADE server (`127.0.0.1:4170`)                          |
| `vp run dev:api`            | Start central Control Plane API (`127.0.0.1:4180`)                 |
| `vp run dev:web`            | Start Vite+ web dev server (`5173`, proxies `/api`)                |
| `vp run dev:desktop`        | Launch thin Electron desktop shell                                 |
| `vp run check`              | Run `effect-tsgo vp check` (format, lint, typecheck, Effect rules) |
| `vp test run`               | Run workspace unit tests (`vite-plus/test`)                        |
| `vp run build`              | Build/check all apps (`apps/*`)                                    |
| `vp fmt` / `vp fmt --check` | Format or verify formatting                                        |

Conventional commits, vertical slices, worktrees for independent tasks. Verify checks, tests, and builds before handing off; see `TASK.md` for current phase progress.
