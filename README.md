# RAXZA Orbit

Lean, fully owned **Agentic Development Environment & Project Control Center** built on a **100% Effect TS** monorepo stack inspired by [`pingdotgg/t3code`](https://github.com/pingdotgg/t3code) (used as an architectural reference, without carrying upstream bloat).

## Architecture

| Path                      | Purpose                                                                                           |
| ------------------------- | ------------------------------------------------------------------------------------------------- |
| `apps/desktop`            | Thin Electron shell (`sandbox: true`, `contextIsolation: true`, `nodeIntegration: false`)         |
| `apps/server`             | Local ADE runtime (Effect HTTP/WS, `node:sqlite`, `node-pty`, Git — runs official CLIs in PTYs)   |
| `apps/api`                | Central Control Plane (100% Effect HTTP, PostgreSQL-ready via `@effect/sql-pg`, fail-closed RBAC) |
| `apps/web`                | React 19 + Vite+ + Tailwind v4 + Base UI + TanStack Router UI                                     |
| `packages/contracts`      | Shared Effect `Schema` domain models, metrics, and fail-closed RBAC permission registry           |
| `packages/client-runtime` | Shared client HTTP/WS runtime & decoders                                                          |
| `packages/shared`         | Small shared runtime helpers (subpath exports, no barrel)                                         |
| `packages/ui`             | Shared Tailwind v4 design tokens & UI primitives                                                  |

## Quick Start

Install [Vite+](https://viteplus.dev/guide/) (`vp`), then:

```sh
vp i
vp run dev:server
vp run dev:web
```

In a second terminal (optional):

```sh
vp run dev:api
vp run dev:desktop
```

## Verification

```sh
vp run check
vp test run
vp run build
```

## Attribution & License

Original Orbit code is built independently on a lean monorepo. Brand icons, planning specs, and reference inspiration: see [LICENSE](./LICENSE), [NOTICE](./NOTICE), [TRADEMARK.md](./TRADEMARK.md), and [docs/orbit/README.md](./docs/orbit/README.md).

Reference archives:

- Pre-rework prototype (Phases 00–02): `https://github.com/fadilsflow/orbit-legacy` (`52ef28d`)
- Full `t3code` reference fork: `https://github.com/fadilsflow/t3code-baseline`
