# Technology stack

| Layer                | Current implementation                                            |
| -------------------- | ----------------------------------------------------------------- |
| Native ADE           | Rust 1.99.1+, Rune, Rune Kit, and anomaly-rune-ui pinned in Cargo |
| Terminal             | System PTYs via `portable-pty`, `vt100`, Rune terminal grid       |
| Local persistence    | `rusqlite` with bundled SQLite, WAL and migrations                |
| Git                  | System Git CLI                                                    |
| Central API scaffold | Node.js 24+, built-in HTTP                                        |
| Central contracts    | Effect 4.2 Schema, metrics, and fail-closed RBAC                  |
| TypeScript tooling   | Vite+, pnpm catalogs, and the Effect type checker                 |

The central Control Plane plans Effect HTTP services, PostgreSQL via `@effect/sql-pg`, and a React 19 management web client.
