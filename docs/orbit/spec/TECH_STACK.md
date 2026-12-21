# Stack

Electron, electron-vite, React 19, TypeScript, Vite, Tailwind v4, shadcn/ui, TanStack Router/Query/Virtual/Table, Zustand, React Hook Form, Lucide, xterm.js with WebGL fallback, node-pty, Node runtime, Git CLI, SQLite (better-sqlite3 candidate), Bun/Hono, PostgreSQL, Drizzle, Better Auth, Zod, Pino, S3-compatible storage, Bun workspaces, Turborepo, Biome, Vitest, Playwright, Docker Compose, Caddy. Pin compatible versions after spike; Electron native ABI rebuild and OS support must be verified. Bun manages workspace tooling, not Electron native runtime.

## UI baseline

shadcn/ui is the primary design system, not an optional component library. Use its official React/Vite/Tailwind v4 monorepo setup and CLI, with a shared `packages/ui` package. Choose and pin a compatible component base and versions during foundation; do not mix incompatible primitive implementations. See DESIGN_SYSTEM.md.
