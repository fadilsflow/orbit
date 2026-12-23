# Verification

```sh
vp run check
vp test run
vp run build
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked -p orbit-ade
```

Vite+ covers Effect schemas, project metrics, and the fail-closed permission registry. Rust tests cover SQLite migration and ownership, real PTY behavior, Git scope, native resume, Tasks, and session lifecycle with temporary workspaces.

Native UI acceptance covers keyboard navigation, theme and focus, sidebar filtering, terminal split and resize, persisted state, and Tasks interactions. Use an isolated `ORBIT_HOME` with Rune diagnostics for UI checks. Live checks of authenticated provider turns and native resume use installed CLIs and disposable project directories.

The planned central services require integration coverage for PostgreSQL, tenant isolation, authorization, metadata-only sync, conflict handling, and recovery.

## Performance targets

- Cold startup at most 3 s, idle memory at most 350 MB, and idle CPU at most 1%.
- Terminal echo p95 at most 30 ms and project switching p95 at most 150 ms.
- Ten concurrent PTYs and near-60 FPS interaction.
- Planned central API reads p95 at most 100 ms and dashboard p95 at most 500 ms.

Record hardware, OS, versions, and workload. Separate Orbit resource usage from provider agents and builds.
