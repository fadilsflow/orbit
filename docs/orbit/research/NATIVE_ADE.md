# Native ADE migration

`vp run dev:desktop` launches the Rust application on macOS. The native binary owns the desktop UI, workspace commands, SQLite, and PTY lifecycle. The management API and Effect contracts are separate from the local ADE.

## Rune implementation

- Orbit pins Rune at `bbd2d2432eeae3c1081cb51c5b8acb3039dd6b9c`. Rune's desktop examples informed native folder picking, menus, clipboard handling, and quit cleanup. A Rust worker owns the database and PTYs. `AppHandle::update` transfers state changes to the UI thread. The native ADE has no loopback server or browser bridge. [Rune Electron guide](https://github.com/anomalyco/rune/blob/bbd2d2432eeae3c1081cb51c5b8acb3039dd6b9c/ELECTRON.md) · [Electron port example](https://github.com/anomalyco/rune/tree/bbd2d2432eeae3c1081cb51c5b8acb3039dd6b9c/examples/electron-port)
- Orbit renders the VT screen through Rune's terminal grid. The UI reuses row objects when their cells match, which lets Rune retain shaping and draw data. `portable-pty` manages the system PTY and `vt100` parses terminal input and output. This integration owns resize, scrollback, key translation, mouse reporting, and terminal responses. [Rune grid source](https://github.com/anomalyco/rune/blob/bbd2d2432eeae3c1081cb51c5b8acb3039dd6b9c/crates/rune-el/src/el/grid.rs)
- Rune Kit supplies controls, Markdown, and the Git diff view. Orbit uses the upstream OpenCode icon pack for supported providers alongside the existing Orbit colors and layout. The gallery demonstrates reusable components, and the OpenCode demo files show how an application composes them. [Component gallery](https://github.com/anomalyco/rune/tree/bbd2d2432eeae3c1081cb51c5b8acb3039dd6b9c/examples/kit-gallery) · [OpenCode theme](https://github.com/anomalyco/rune/tree/bbd2d2432eeae3c1081cb51c5b8acb3039dd6b9c/themes/opencode)
- Debug builds include Rune scripts, element trees, and PNG snapshots. Use an isolated `ORBIT_HOME` and `--realtime` when checking asynchronous startup and PTY updates. The macOS bundle excludes the diagnostics feature. [Rune headless tools](https://github.com/anomalyco/rune/blob/bbd2d2432eeae3c1081cb51c5b8acb3039dd6b9c/crates/rune/README.md#agent-tooling)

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
