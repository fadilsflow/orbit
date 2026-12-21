# Runtime

Local ADE execution lives in **`apps/server`** (`@orbit/server`), written in **Effect 4.2** and supervised by the thin Electron shell (`apps/desktop`) in desktop mode — while remaining completely independent of Electron so web/headless dev uses the exact same server.

Orbit is **terminal-first**: it does **not** implement custom Chat UI, screen scraping, or structured provider SDK adapters (Codex App Server JSON-RPC / Claude Agent SDK). Every session is a real **`node-pty`** process running a user shell or an official provider CLI (`claude`, `codex`, `opencode`, or custom command).

## Subsystems (Effect services)

- **LocalStore (`node:sqlite`):** WAL-enabled embedded SQLite (`DatabaseSync`), foreign keys on, versioned schema migrations (`schema_migrations`, `projects`, `terminal_sessions`; planned: `local_worktrees`, `terminal_layouts`, `terminal_snapshots`, `preferences`, `sync_outbox`, `sync_cursors`). Zero native SQLite ABI rebuild needed on Node `>= 24`.
- **Terminal Manager (`node-pty`):**
  - Spawn, write, resize, attach, detach, kill, and restart PTYs with strict `cwd` validation inside registered project/worktree paths.
  - Presets map cleanly to commands (`shell` → user `$SHELL`, `claude` → `claude`, `codex` → `codex`, `opencode` → `opencode`, `custom` → user-supplied executable/command).
  - Bounded ring buffer / snapshot storage per session (e.g. `10k` scrollback lines / `1MB` snapshot cap) with explicit `truncated: true` notice when trimmed.
  - WebSocket streaming using `TerminalClientFrame` (`input`, `resize`, `ack`, `attach`, `detach`) and `TerminalServerFrame` (`output`, `snapshot`, `status`, `error`) from `@orbit/contracts/domain`.
  - Batching `8–16ms` / `64KB` frames with `ack`-based backpressure so heavy agent output never freezes the UI.
- **Git & Worktree Manager:** asynchronous Git CLI calls with timeout and bounded output; repository root & branch detection; isolated `orbit/<name>` worktrees for parallel agent CLIs; no destructive Git without explicit user consent.
- **Sync Worker:** transactional metadata-only outbox pushing allowlisted session metadata (`id`, `projectId`, `preset`, `branch`, `status`, `linkedTaskId`, timestamps) to `apps/api`. **Never sync private prompts, source code, or terminal output.**

## Lifecycle & limits

- Renderer reload must not kill live PTYs; reattaching replays the bounded snapshot and resumes live output seamlessly.
- Graceful server shutdown closes active PTYs, WebSocket/HTTP listeners, and SQLite cleanly.
- No promise of live PTY survival across OS restart; persisted session metadata + bounded scrollback snapshot remain readable after restart, with one-click restart in the same `cwd` / worktree.
