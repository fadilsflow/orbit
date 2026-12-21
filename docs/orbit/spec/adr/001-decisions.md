# Consolidated Architecture Decisions

## ADR-001 — Lean 100% Effect TS Monorepo (2026-12-21)

- **Context:** After evaluating both the original Bun/Hono/Zod/Better Auth/Biome prototype (`orbit-legacy`, `52ef28d7`) and a full fork of `pingdotgg/t3code` (41,030 files), the full `t3code` repository carried too much unused surface area (`mobile`, `marketing`, `infra/relay`, Clerk, `gt-i18n`, Rust helpers), while Orbit benefited strongly from `t3code`'s core toolchain and architecture patterns.
- **Decision (Accepted):** Build a **lean, fully owned 100% Effect TS monorepo** using:
  - **pnpm** (`catalog:`) + **Vite+ (`vp`)** + **`@effect/tsgo`**
  - **Effect 4.2.0** across `packages/contracts`, `packages/client-runtime`, `apps/server`, and `apps/api`
  - **Node `node:sqlite`** (WAL) for local ADE storage (zero native SQLite ABI rebuild)
  - **`@effect/sql-pg`** + PostgreSQL for central Control Plane storage
  - **React 19 + Tailwind v4 + `@base-ui/react` + `@tanstack/react-router`** for `apps/web` & `packages/ui`
  - **Thin Electron shell** (`apps/desktop`) supervising local `@orbit/server`
  - **No Clerk / T3 Connect relay** dependency; keep `pingdotgg/t3code` purely as an external architectural/UX reference (`fadilsflow/t3code-baseline`).
- **Consequences:** 99.6% smaller repo (119 tracked files vs 41,030), one unified language/runtime paradigm (Effect TS) across client contracts, local server, and central API, fast checks/builds (< 1s), and full ownership of privacy/RBAC boundaries. Auth, RBAC, and Control Center CRUD are implemented directly in Effect services rather than delegating to Better Auth/Hono/Clerk.

## UI-001 — Base UI + shadcn/ui patterns (updated 2026-12-21)

- **Accepted:** `@base-ui/react` + shadcn/ui composition patterns inside `packages/ui` (`@orbit/ui`) with Tailwind v4 semantic tokens. Visual density and layout remain guided by `docs/orbit/reference-prototype.html`. Specialized libraries remain for terminal (`xterm.js`), diffs/trees (`@pierre/diffs`, `@pierre/trees`), drag-and-drop (`@dnd-kit/*`), and rich notes (`@tiptap/react`).

## ADR-002 — Terminal-First ADE (2026-12-21)

- **Context:** Building and maintaining custom Chat UIs and structured SDK/JSON-RPC adapters per coding-agent provider slows iteration and breaks as official CLIs evolve.
- **Decision (Accepted):** Remove custom Chat UI and structured provider SDK adapters from scope. Orbit's ADE focuses strictly on an **Orca-inspired terminal workspace** (`Projects → Sessions` sidebar + recursive **split terminals** powered by `node-pty` and `@xterm/xterm` WebGL) where developers run official agent CLIs (`claude`, `codex`, `opencode`, etc.) directly inside PTYs.
- **Reference:** `stablyai/orca` (MIT) serves strictly as an external UX/layout reference; keep Orbit on its lean 100% Effect TS monorepo stack.

## Superseded archives

- Pre-rework prototype (Bun/Electron/Zod/Radix/Biome, Phases 00–02): `https://github.com/fadilsflow/orbit-legacy` (`52ef28d7`).
- Full `t3code` reference fork: `https://github.com/fadilsflow/t3code-baseline` (local branch `archive/t3code-full-base`).
