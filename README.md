# RAXZA Orbit

Orbit is a terminal-first developer workspace with a native Rust and Rune ADE for Apple Silicon and an Effect TypeScript control plane.

## Native macOS ADE

Install [Vite+](https://viteplus.dev/guide/) and Rust 1.99.1 or later, then run:

```sh
vp i
vp run dev:desktop
```

Open a project folder in Orbit. Use **New shell** or `⌘T` for a shell, `⌘D` to split right, `⌘⇧D` to split down, and `⌘K` for coding-agent presets and quick commands. Settings lets you configure the executables and arguments for Codex, Claude Code, Antigravity, and OpenCode. Orbit launches the installed CLIs in PTYs.

```sh
vp run build:macos
open dist/Orbit.app
```

The packaging command produces an ad-hoc signed Apple Silicon app for local use. Orbit uses the existing `~/.orbit/local.sqlite` database and its worktrees. Choose `ORBIT_HOME` to use a separate workspace. Close the legacy local runtime before opening the same workspace in the native app. Session history can reopen retained output, and exact agent resume uses the provider's recorded conversation ID.

## Architecture

| Path                 | Purpose                                                                    |
| -------------------- | -------------------------------------------------------------------------- |
| `apps/ade`           | Rune desktop UI, native PTYs, SQLite, Git, task and agent services in Rust |
| `apps/api`           | Central Control Plane with Effect HTTP and shared fail-closed RBAC         |
| `apps/web`           | React and Vite+ web client, with the legacy browser ADE                    |
| `apps/server`        | Legacy Effect HTTP and WebSocket runtime for the browser ADE               |
| `apps/desktop`       | Legacy sandboxed Electron launcher                                         |
| `packages/contracts` | Effect Schema models, metrics, and the shared permission registry          |

## Legacy browser and Electron ADE

```sh
vp run dev:server
vp run dev:web
vp run dev:desktop:legacy
```

The browser development URL is `http://127.0.0.1:5173`. For the built browser app, start `@orbit/server` and open `http://127.0.0.1:4170`. The legacy Electron launcher also accepts `ORBIT_WEB_URL=http://127.0.0.1:4170`.

## Verification

```sh
vp run check
vp test run
vp run build
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked -p orbit-ade
```

See the [native migration record](./docs/orbit/research/NATIVE_ADE.md) for ownership and validation details.

## Attribution & License

Original Orbit code is built independently on a lean monorepo. Brand icons, planning specs, and reference inspiration: see [LICENSE](./LICENSE), [NOTICE](./NOTICE), [TRADEMARK.md](./TRADEMARK.md), and [docs/orbit/README.md](./docs/orbit/README.md).

Reference archives:

- Pre-rework prototype (Phases 00–02): `https://github.com/fadilsflow/orbit-legacy` (`52ef28d`)
- Full `t3code` reference fork: `https://github.com/fadilsflow/t3code-baseline`
