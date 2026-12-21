# Runtime

Local ADE execution lives in **`apps/server`** (`@orbit/server`), written in **Effect 4.2** and supervised by the thin Electron shell (`apps/desktop`) in desktop mode — while remaining completely independent of Electron so web/headless dev uses the exact same server.

## Subsystems (Effect services)

- **LocalStore (`node:sqlite`):** WAL-enabled embedded SQLite (`DatabaseSync`), foreign keys on, versioned schema migrations (`projects`, `sessions`, `terminal_sessions`, `terminal_logs`, `provider_configs`, `preferences`, `drafts`, `sync_outbox`, `sync_cursors`). Zero native SQLite ABI rebuild needed on Node `>= 24`.
- **Provider Registry & Adapters:** detect, start, resume, send, approve, interrupt, stop, and stream normalized events for **Codex App Server** (JSON-RPC over stdio), **Claude Code Agent SDK**, and **generic CLI** (via PTY). Capability flags distinguish structured chat, resume, approvals, model selection, usage, and tool events. No screen scraping for structured chat.
- **Session Manager:** separate persistent session state (`active` / `archived`), run state (`starting` / `idle` / `working` / `awaiting_approval` / `interrupted` / `completed` / `failed` / `stopped`), and connection state (`connected` / `disconnected`). Normalize events with `sessionId`, `runId`, `sequence`, `eventId`, `schemaVersion`, and UTC `timestamp`.
- **Approval Manager:** default new Codex/Claude sessions to read-only / lowest-privilege policy where supported; route recognized command approvals explicitly to the user; fail closed on unsupported callbacks or escalations.
- **Terminal Manager (`node-pty`):** real PTY shells over bounded WebSocket/MessagePort streams with `input` / `output` / `resize` / `ack` / `exit` frames, explicit truncation notices, batching (`8–16ms`, `64KB` batches, `1MB` in-flight), `10k` scrollback, and bounded log retention (`<= 50MB`).
- **Git & Worktree Manager:** asynchronous Git CLI calls with timeout and bounded output; repository path validation; isolated `orbit/<name>` worktrees recommended for parallel edits; no destructive Git without explicit user consent.
- **Sync Worker:** transactional metadata-only outbox pushing allowlisted summaries/events to `apps/api` (`max 100` events/batch) with retry/backoff and per-event receipt reconciliation. Never sync raw source code, private prompts, or terminal logs.

## Lifecycle & limits

- Renderer reload must not kill live PTYs or agent sessions.
- Graceful server shutdown closes active PTYs, provider subprocesses, HTTP/WS listeners, and SQLite cleanly. No promise of live-process survival across OS restart.
- Default concurrency: 4 live agent sessions (configurable up to 10 subject to system resources).
- Context injection stays compact: task, branch, changes, notes, blocker, and next action (never resend full chat history automatically).
