# Repository and standards

apps/desktop (main/preload/renderer), apps/web, apps/api; packages/app (shared React features and platform adapters), ui, contracts, api-client, auth, database, local-storage, runtime, providers, terminal, git, config. infrastructure/docker,caddy; tests/integration,e2e,security,fixtures; benchmarks; research; scripts. Shared contracts platform-independent. UI/app/web cannot import native modules or database. Runtime cannot import React/Electron. Feature-based React; API modules routes/service/repository/policy. Strict TS, kebab-case files, PascalCase types/components, camelCase functions, snake_case SQL, dot events/permissions. Query owns server state; Zustand UI state; runtime owns processes; SQLite history; xterm owns output. Use semantic design tokens, compact desktop density, accessible keyboard/focus, resizable panels, dedicated Settings sidebar. Reference prototype governs visuals; no decorative clutter. Loading/empty/error/offline/forbidden states. Commands planned: bun run dev:desktop, dev:web, dev:api, build, typecheck, lint, test, test:integration, test:e2e, db:migrate, db:seed, benchmark, check. Conventional commits, protected main, worktrees for independent tasks. Verify boundaries and actual test results.

## UI implementation workflow

Read DESIGN_SYSTEM.md and official shadcn documentation. Configure components.json and package exports/aliases for the shared UI package and consuming apps; verify Tailwind scans shared sources. Discover, install, compose, theme, then test. Keep business-specific patterns in shared app features, generic patterns in packages/ui, and native integrations outside UI primitives. Avoid duplicate components and wrappers without a concrete purpose.

## Phase 01 workspace

Run `bun install --frozen-lockfile` and `bun run rebuild:native` on macOS arm64. Use `bun run dev:desktop` for Orbit Desktop and `bun run dev:web` for Orbit Web. Run `bun x playwright install chromium` once for the browser tests, then use `bun run check` for strict TypeScript, Biome, both production builds and the test suite.

The desktop and web apps share the React shell in `packages/app`, Radix Nova shadcn source and Tailwind v4 tokens in `packages/ui`, and validated contracts in `packages/contracts`. Desktop main owns the native folder picker and grants access to reveal registered local folders. The Node utility process owns SQLite and the PTY. The web adapter keeps appearance preferences in browser storage. The current project selection is scoped to the window.

Run `bun x --no-install shadcn info --cwd apps/web --json` to inspect the shared registry configuration. The desktop has an equivalent `components.json`. Add official components from either app with the locally pinned CLI. The project-local Codex configuration launches the same locked CLI as the MCP server. Codex loads project configuration for trusted projects. The project shadcn skill contains the official guidance with its automatic unpinned CLI invocation removed. [shadcn monorepo guide](https://ui.shadcn.com/docs/monorepo) · [Codex project configuration](https://developers.openai.com/codex/config-basic/)

## Phase 02 desktop workflow

Open a folder in **Projects** to register it in the local database. A registered Git checkout root shows status, individual staged or unstaged diffs, and its worktrees. **Create worktree** creates an `orbit/<name>` branch at the checkout's current `HEAD` and opens the new worktree from Orbit's local data directory. Project notes and the next action stay in SQLite.

Use **New terminal** to open a shell in a registered folder or run an executable with one argument per line. Terminal tabs support a two-way split and retain scrollback while the app runs. **Terminal history** opens recent transcripts after restart.

Select a registered folder, open **Codex**, and name a session. The local Codex CLI must be installed and authenticated. **Settings → Providers** controls the model ID and sandbox for new sessions. A stopped or previously opened conversation resumes its Codex thread when you send another message.

Run `ORBIT_TEST_CODEX=1 bun run test` to include authenticated desktop tests with disposable local folders and synthetic prompts. The ordinary suite skips the account-dependent tests. For a local macOS arm64 package, build first and run `bun run package:mac -c.directories.output=release/phase-02`.
