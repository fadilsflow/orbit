# Local execution runtime

The native ADE runs as one Rust process. Rune sends typed workspace requests and receives state and terminal updates from a worker. Provider callbacks run the native executable in its hook entry mode.

- **Workspace and storage.** The worker opens a user-private SQLite database in WAL mode with foreign keys enabled. Versioned migrations preserve existing projects, sessions, layouts, snapshots, preferences, and tasks. A workspace lease prevents concurrent runtime ownership.
- **Terminal I/O.** `portable-pty` owns the system PTY. `vt100` parses terminal state for the Rune terminal grid. Orbit manages resize, input, scrollback, mouse reporting, and terminal responses. Workspace layouts persist per project and optional worktree.
- **Agent Sessions.** Orbit starts the official CLI with the selected working directory. Provider hooks and local observations update activity, titles, and native session IDs. Exact resume requires a recorded and validated provider ID. Terminal exit retains the session record and its available history.
- **Agent Chat.** Each chat session spawns a configured ACP launcher (OpenCode and Antigravity expose `acp` directly; Claude Code and Codex use their ACP adapters, with per-provider overrides in preferences). The worker performs JSON-RPC over stdio, scopes `fs/read_text_file` and `fs/write_text_file` requests to the checkout, streams Markdown/thought/tool/plan updates, surfaces permission requests, applies model/mode config options, and persists the folded transcript. Exact resume uses `session/load` when advertised; unsupported resume fails visibly instead of starting a fresh conversation. Chats share tasks, workspace scopes, sidebar lifecycle, notifications, and terminal launch.
- **Git and Tasks.** Git operations validate the selected project or worktree. Tasks can link multiple Agent Sessions and remain independent of PTY status.
- **Shutdown.** The runtime finishes live terminal processes, persists available snapshots, and releases workspace ownership.

Private prompts, terminal output, and source files stay on the developer's machine. The central metadata outbox is planned.
