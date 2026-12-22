# RAXZA Orbit

Lean, fully owned **Agentic Development Environment & Project Control Center** built on a **100% Effect TS** monorepo stack inspired by [`pingdotgg/t3code`](https://github.com/pingdotgg/t3code) (used as an architectural reference, without carrying upstream bloat).

## Architecture

| Path                      | Purpose                                                                                           |
| ------------------------- | ------------------------------------------------------------------------------------------------- |
| `apps/desktop`            | Thin Electron shell (`sandbox: true`, `contextIsolation: true`, `nodeIntegration: false`)         |
| `apps/server`             | Local ADE runtime (Effect HTTP/WS, `node:sqlite`, `node-pty`, Git — runs official CLIs in PTYs)   |
| `apps/api`                | Central Control Plane (100% Effect HTTP, PostgreSQL-ready via `@effect/sql-pg`, fail-closed RBAC) |
| `apps/web`                | React 19 + Vite+ + Tailwind v4 + Base UI + TanStack Router UI                                     |
| `packages/contracts`      | Shared Effect `Schema` domain models, metrics, and fail-closed RBAC permission registry           |
| `packages/client-runtime` | Shared client HTTP/WS runtime & decoders                                                          |
| `packages/shared`         | Small shared runtime helpers (subpath exports, no barrel)                                         |
| `packages/ui`             | Shared Tailwind v4 design tokens & UI primitives                                                  |

## Quick Start

Install [Vite+](https://viteplus.dev/guide/) and run `vp i`. Start the local runtime and web client in separate terminals.

```sh
vp run dev:server
vp run dev:web
```

Open `http://127.0.0.1:5173` and add an absolute path to a local project folder. Git worktrees and source control are available when the registered folder is a repository root. Orbit runs the selected shell or agent executable from your PATH. Settings can override each executable and its arguments.

The optional Electron window uses the same workspace. Run `vp run dev:desktop` while the web client and runtime are running. For a built workspace, run `vp run build`, start `@orbit/server`, and open `http://127.0.0.1:4170` or launch Electron with `ORBIT_WEB_URL=http://127.0.0.1:4170`.

The runtime keeps its SQLite database and Orbit-created worktrees under `~/.orbit`. Set `ORBIT_HOME` before starting the runtime to use a separate data directory. Closing a live pane or tab asks for confirmation before stopping its terminals and deleting their saved history.

In the workspace, `Ctrl+T` opens a shell tab. On macOS, `⌘T` also opens a shell tab, `⌘D` splits right, and `⌘⇧D` splits down. Right-click the terminal or pane header for its actions. Drag the header onto another pane to rearrange it or onto a tab to move it there. Use the Electron window for shortcuts that a browser reserves for its own tabs.

On macOS, press `⌘R` to rename the active tab. Type `exit` or press `Ctrl+D` on an empty shell prompt to close its pane. Its scrollback stays in Session history. Right-click a project and choose **Edit project** to change its label and mark.

Orbit titles unnamed agent sessions from the first submitted prompt. On macOS and Linux, it reads Codex's local session record for that terminal. Orbit sets up local Antigravity and Claude Code naming hooks before starting their presets or a new shell with those CLIs on PATH. Existing hooks are preserved. Reopen an agent session that started before its hook was installed. Manual titles take priority. **Settings → Launch presets → Automatic session titles** has hook configuration for custom setups.

Each project folder and linked Git worktree has its own terminal tabs and splits. Use the arrows above the sidebar or `⌘⌥←` and `⌘⌥→` to revisit workspaces. Use `⌘⇧[` and `⌘⇧]` to cycle tabs within the current workspace.

The launch picker includes Codex (`codex`) and Antigravity (`agy`). On macOS and Linux, the sidebar also identifies these and other supported agent CLIs when they run in the foreground of an Orbit shell. The command palette offers **Resume Codex**, which opens Codex's terminal picker when you leave the ID empty, and **Resume Antigravity**, which accepts an ID from `agy conversations list`. An explicit ID stays with the local Orbit session for restart.

## Verification

```sh
vp run check
vp test run
vp run build
```

## Attribution & License

Original Orbit code is built independently on a lean monorepo. Brand icons, planning specs, and reference inspiration: see [LICENSE](./LICENSE), [NOTICE](./NOTICE), [TRADEMARK.md](./TRADEMARK.md), and [docs/orbit/README.md](./docs/orbit/README.md).

Reference archives:

- Pre-rework prototype (Phases 00–02): `https://github.com/fadilsflow/orbit-legacy` (`52ef28d`)
- Full `t3code` reference fork: `https://github.com/fadilsflow/t3code-baseline`
