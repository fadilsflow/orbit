# RAXZA Orbit

Orbit is a terminal-first developer workspace for Apple Silicon. Its native ADE uses Rust and Rune for local projects, split terminals, Agent Sessions, Git, and Tasks.

## Native macOS ADE

Install Rust 1.99.1 or later, then run:

```sh
cargo run --locked -p orbit-ade
```

Open a project folder in Orbit. Use **New shell** or `⌘T` for a shell, `⌘D` to split right, `⌘⇧D` to split down, and `⌘K` for coding-agent presets and quick commands. Settings lets you configure the installed Codex, Claude Code, Antigravity, and OpenCode CLIs. Orbit runs them in system PTYs and resumes agent conversations using their recorded provider IDs.

The **Chat** view adds a native, provider-agnostic Agent Chat over the Agent Client Protocol (ACP) for the same agents: streaming Markdown, reasoning and tool cards, plans, permission prompts, model/mode pickers, slash commands, task links, and exact saved-chat resume. ACP launchers can be overridden in Settings → Agent executables.

```sh
apps/ade/package-macos.sh
open dist/Orbit.app
```

The script builds an ad-hoc signed app for local use. Orbit opens and migrates the existing `~/.orbit/local.sqlite` database. Set `ORBIT_HOME` to use a separate workspace.

## Repository layout

| Path                 | Purpose                                                                                         |
| -------------------- | ----------------------------------------------------------------------------------------------- |
| `apps/ade`           | Rune UI, Anomaly Rune UI, system PTYs, local SQLite, Git, Tasks, Agent Sessions, and Agent Chat |
| `apps/api`           | Central Control Plane scaffold with health and RBAC endpoints                                   |
| `packages/contracts` | Effect Schema models, metrics, and the fail-closed RBAC registry                                |
| `packages/shared`    | Central API runtime utilities                                                                   |

The management Control Center is planned. Private prompts, source code, chat transcripts, and terminal output stay on the developer's machine.

## Verification

Install [Vite+](https://viteplus.dev/guide/) and Node.js 24 or later for the central API and contract checks.

```sh
vp i
vp run check
vp test run
vp run build
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked -p orbit-ade
```

See the [Orbit specifications](./docs/orbit/README.md) for architecture, design, and research.

## Attribution and license

See [LICENSE](./LICENSE), [NOTICE](./NOTICE), and [TRADEMARK.md](./TRADEMARK.md).
