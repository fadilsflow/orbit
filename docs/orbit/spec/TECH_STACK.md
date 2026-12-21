# Stack

Lean **100% Effect TS** monorepo managed with **pnpm** (`catalog:`) and **Vite+ (`vp`)** (`Oxlint` + `Oxfmt` + `vp test` + `vp build`) with **`@effect/tsgo`** type-checking.

| Layer                                             | Technology                                                                                                                                                                           |
| ------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Toolchain & workspace                             | **pnpm** (`catalog:`), **Vite+ (`vp` 1.9.0)**, **`@effect/tsgo` (0.76.2)**, Node `>=24`                                                                                              |
| Core paradigm & contracts                         | **Effect 4.2.0** (`effect`, `Schema`, `@effect/platform-node`)                                                                                                                       |
| Local ADE server (`apps/server`)                  | Node runtime, Effect HTTP / WebSocket (`effect/http`, `effect/socket`), **`node:sqlite`** (`DatabaseSync`, WAL), **`node-pty`**, Git CLI (runs official agent CLIs directly in PTYs) |
| Terminal UI (`apps/web`)                          | **`@xterm/xterm`** (`addon-fit`, `addon-webgl`, `addon-web-links`, `addon-search`, `addon-serialize`, `addon-unicode11`) + optional `@xterm/headless` server snapshot                |
| Central Control Plane (`apps/api`)                | **100% Effect** (`@effect/platform-node`, `effect/http`), **PostgreSQL** via **`@effect/sql-pg` (4.2.0)**, Effect-managed auth/sessions/RBAC, private S3-compatible object storage   |
| Shared client runtime (`packages/client-runtime`) | Effect `Schema` decoders, HTTP/WS client, **`@effect/atom-react` (4.2.0)**                                                                                                           |
| UI (`apps/web`, `packages/ui`)                    | **React 19.3**, **Tailwind v4.3**, **`@base-ui/react`** + shadcn/ui composition, **`@tanstack/react-router`**, Lucide icons                                                          |
| Specialized ADE/PM UX (added per phase)           | `@pierre/diffs` & `@pierre/trees`, `@dnd-kit/*` (Kanban & pane reordering), `@tiptap/react` (notes & decisions)                                                                      |
| Desktop shell (`apps/desktop`)                    | Thin **Electron 44** shell (`sandbox: true`, `contextIsolation: true`, `nodeIntegration: false`)                                                                                     |
| Testing & ops                                     | `vp test` (`vite-plus/test`), Playwright (web/Electron E2E), Docker Compose, Caddy                                                                                                   |

## Explicitly excluded reference bloat

- **`stablyai/orca`** (MIT) is used purely as a UX/layout reference for **Projects → Sessions sidebar** and **split terminals**; do **not** pull in Monaco, mobile, cloud relay, `native/*` Rust addons, `posthog-node`, `transcribe-cpp`, `pdfjs-dist`, `katex`, or `react-i18next`.
- **`pingdotgg/t3code`** (MIT) is used purely as an Effect/toolchain architectural reference (`fadilsflow/t3code-baseline`); do **not** pull in custom chat UI, structured provider SDK adapters, `mobile`, `marketing`, `infra/relay`, Clerk, or `gt-i18n`.

## UI baseline

**Base UI (`@base-ui/react`) + shadcn/ui patterns** form the primary design system inside `packages/ui`. Keep primitive implementations consistent and Tailwind v4 semantic tokens centered in `packages/ui/src/styles.css`. See [DESIGN_SYSTEM.md](./DESIGN_SYSTEM.md).
