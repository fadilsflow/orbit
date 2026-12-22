# Runtime

Local ADE execution lives in **`apps/server`** (`@orbit/server`), written in **Effect 4.2** and supervised by the thin Electron shell (`apps/desktop`) in desktop mode — while remaining completely independent of Electron so web/headless dev uses the exact same server.

Orbit is **terminal-first**: structured agent chat is deferred to a future release, and Orbit does **not** implement screen scraping or structured provider SDK adapters (Codex App Server JSON-RPC / Claude Agent SDK). Every session runs in a real **`node-pty`** process executing either a generic shell/custom command or a first-class **Agent Session** wrapping an official provider CLI (`claude`, `codex`, `antigravity`, `opencode`).

## Subsystems (Effect services)

- **LocalStore (`node:sqlite`):** WAL-enabled embedded SQLite (`DatabaseSync`), foreign keys on, additive versioned schema migrations (`schema_migrations`, `projects`, `terminal_sessions`, `workspace_layouts`, `terminal_snapshots`, `quick_commands`, `preferences`, `local_worktrees`, `task_counters`, `task_workflow_states`, `tasks`, `task_checklist_items`, `task_notes`, `task_activity`; planned Phase 02: `sync_outbox`, `sync_cursors`). Zero native SQLite ABI rebuild needed on Node `>= 24`.
- **Agent Session & Provider Verification:**
  - Verified native resume and initial context injection per installed CLI (never assumed identical):
    - **`codex`:** initial prompt as positional `[PROMPT]`; exact resume via `codex resume <uuid>`; native UUID captured from open rollout filename (`rollout-...-<uuid>.jsonl`).
    - **`claude`:** initial prompt as positional `[prompt]`; Orbit assigns `--session-id <uuid>` on launch (and captures `session_id` from hooks); exact resume via `claude --resume <uuid>`.
    - **`antigravity` (`agy`):** initial prompt via `--prompt-interactive <prompt>`; native conversation UUID captured from hook `transcript` payload; exact resume via `agy --conversation <uuid>`.
    - **`opencode`:** initial prompt via `--prompt <prompt>`; exact resume via `opencode --session <id>` **only after verifying the session exists** via `opencode session list --format json` (since OpenCode otherwise creates a new session).
  - Never silently starts a new conversation when native resume fails; surfaces an explicit error and recovery path.
  - Multiple live Agent Sessions on the same canonical working directory produce an explicit concurrency warning.
  - Stopping an Agent Session terminates the PTY while preserving the session record, snapshot, and `nativeSessionId` for resume; archiving requires the session to be stopped and preserves history.
- **Terminal Manager (`node-pty`):**
  - Spawn, write, resize, attach, detach, stop, kill, resume, and restart PTYs with strict `cwd` validation inside registered project/worktree paths.
  - Presets map cleanly to commands (`shell` → user `$SHELL`, `claude` → `claude`, `codex` → `codex`, `antigravity` → `agy`, `opencode` → `opencode`, `custom` → user-supplied executable/command).
  - Bounded ring buffer / snapshot storage per session (`1MB` snapshot cap) with explicit `truncated: true` notice when trimmed.
  - WebSocket streaming using `TerminalClientFrame` (`input`, `resize`, `ack`, `attach`, `detach`) and `TerminalServerFrame` (`output`, `snapshot`, `geometry`, `status`, `agent-activity`, `error`) from `@orbit/contracts/domain`.
  - Batching `12ms` / `64KB` frames with `ack`-based backpressure so heavy agent output never freezes the UI.
- **Git & Optional Worktree Manager:** asynchronous Git CLI calls with timeout and bounded output; repository root & branch detection; optional `orbit/<name>` worktrees (never required for Tasks or Agent Sessions); no destructive Git without explicit user consent.
- **Sync Worker (planned Phase 02):** transactional metadata-only outbox pushing allowlisted session/task metadata (`id`, `projectId`, `preset`, `branch`, `status`, `linkedTaskId`, timestamps) to `apps/api`. **Never sync private prompts, source code, or terminal output.**

## Lifecycle & limits

- Renderer reload must not kill live PTYs; reattaching replays the bounded snapshot and resumes live output seamlessly.
- Graceful server shutdown closes active PTYs, WebSocket/HTTP listeners, and SQLite cleanly.
- No promise of live PTY survival across OS restart; persisted session metadata + bounded scrollback snapshot remain readable after restart, with one-click restart in the same `cwd` / worktree.
