# Native ADE migration

`vp run dev:desktop` launches the Rust application on macOS. The native binary owns the desktop UI, workspace commands, SQLite, and PTY lifecycle. The management API and Effect contracts are separate from the local ADE.

## Rune implementation

- Orbit pins Rune at `fe9b5cfd5409a32d66958d3ecad4645197ae2c75` and Anomaly's shared UI layer at `anomaly-rune-ui` `c173ff532bf40f114d5deabdd90ddb261b7c2934`. Rune's desktop examples informed native folder picking, menus, clipboard handling, and quit cleanup. A Rust worker owns the database and PTYs. `AppHandle::update` transfers state changes to the UI thread. The native ADE has no loopback server or browser bridge. [Rune Electron guide](https://github.com/anomalyco/rune/blob/fe9b5cfd5409a32d66958d3ecad4645197ae2c75/ELECTRON.md) · [Electron port example](https://github.com/anomalyco/rune/tree/fe9b5cfd5409a32d66958d3ecad4645197ae2c75/examples/electron-port)
- `anomaly-rune-ui` supplies Orbit's `Paint`, density profiles, shared theme/kit, `SettingsShell`/`SettingsRow`, `ShortcutRecorder`, `PermissionChecklist`, `CommandPalette`, `ModalSheet`, `ActionMenu`, `Picker`, `StatusPill`, `Callout`, `EmptyState`, and `AboutPane`. Orbit keeps its terminal-first layout with native Rune Kit `SplitView`, `Toolbar`, `Sidebar`, and `SidebarRow`, and mounts overlays through Rune Kit's root layer.
- Orbit renders the VT screen through Rune's terminal grid. The UI reuses row objects when their cells match, which lets Rune retain shaping and draw data. `portable-pty` manages the system PTY and `vt100` parses terminal input and output. This integration owns resize, scrollback, key translation, mouse reporting, and terminal responses. [Rune grid source](https://github.com/anomalyco/rune/blob/fe9b5cfd5409a32d66958d3ecad4645197ae2c75/crates/rune-el/src/el/grid.rs)
- Rune Kit supplies controls, Markdown, and the Git diff view. Orbit uses the upstream OpenCode icon pack, provider icons, and typography alongside the shared Anomaly status colours, accents, and density profiles. Settings, shortcuts, modals, menus, pickers, and the command palette come from `anomaly-rune-ui`; Orbit stores shortcuts as Rune `Chord`/`Shortcut` values and records them through the shared shortcut recorder. [Component gallery](https://github.com/anomalyco/rune/tree/fe9b5cfd5409a32d66958d3ecad4645197ae2c75/examples/kit-gallery) · [OpenCode theme](https://github.com/anomalyco/rune/tree/fe9b5cfd5409a32d66958d3ecad4645197ae2c75/themes/opencode)
- Local notifications use `rune-notify` and the shared Permissions pane. Notifications are optional and only surface agent completion/attention/error summaries; the app works without them and reports their real macOS permission state.
- Debug builds include Rune scripts, element trees, PNG snapshots, and named scenes (`settings`, `settings-shortcuts`, `settings-permissions`, `settings-about`, `tasks`, `control`, `palette`, `new-session`, `new-session-picker`). Use an isolated `ORBIT_HOME` and `--realtime` when checking asynchronous startup and PTY updates. The macOS bundle excludes the diagnostics feature. [Rune headless tools](https://github.com/anomalyco/rune/blob/fe9b5cfd5409a32d66958d3ecad4645197ae2c75/crates/rune/README.md#agent-tooling)

## Storage and operation

- The native ADE retains Orbit's SQLite tables and workspace layout JSON. It applies migrations transactionally, including the move from project-wide layouts to worktree-scoped layouts. A workspace lease and startup check protect migration of databases opened by older installations.
- Native process launching keeps project source, terminal snapshots, prompts, and hook metadata local. Provider hooks retain local conversation identifiers, a bounded title, and activity. Exact resume validates the ID and checks OpenCode's conversation list before launching. A typed Launch request carries the selected preset, checkout, and optional task context.

## Verified in this run

- Opened an ad-hoc signed arm64 bundle in a native macOS window.
- Drove live shell input, real split panes, and task creation through Rune scripts at 2× scale. Started all four installed coding-agent CLIs in native PTYs with their version flag and verified their output and exit status.
- Opened a private SQLite backup from the existing installation and compared projects, sessions, layouts, snapshots, quick commands, preferences, tasks, workflow states, checklist items, notes, and activity. Data matched except for the expected lifecycle fields on interrupted terminals. SQLite integrity and foreign-key checks passed.

## Parity still to verify

- Run authenticated turns and exact-resume checks with all four providers on representative repositories. The tests verify launch arguments and failure behavior with isolated fixtures.
- Compare command and mouse behavior across full-screen TUIs and confirm native IME input on multiple keyboard layouts. The VT engine resizes its grid without xterm-style line reflow. Native terminal link detection currently recognizes visible HTTP and HTTPS text.
- Compare the native Tasks layouts and project appearance controls against the approved reference. The native UI uses the stored GitHub login to load an avatar from GitHub’s avatar service.
- Verify product signing and notarization before distributing the app. The packaging command signs for local use.
