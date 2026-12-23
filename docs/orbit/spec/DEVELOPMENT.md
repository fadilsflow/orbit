# Development

- `apps/ade` owns the native ADE, SQLite migrations, and the macOS packaging script.
- `apps/api` owns the central HTTP service. `packages/contracts` provides pure schemas, metrics, and RBAC. `packages/shared` provides the API environment helper.
- `docs/orbit` holds the current specifications, design references, and evaluation plan.

Run the ADE with `cargo run --locked -p orbit-ade`. Point `ORBIT_HOME` at a temporary directory when testing migrations, provider hooks, or terminal lifecycle.

Run `vp i` and `vp run dev:api` for central API development. The default API address is `127.0.0.1:4180`. The planned management client should call same-origin `/api` and proxy that path in Vite development.

Keep ADE services independent of the central API. Use the workspace worker for database, PTY, and Git operations. See [verification](TESTING.md) for the check commands.
