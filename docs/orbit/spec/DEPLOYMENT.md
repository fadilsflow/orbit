# Deployment

## Desktop (`apps/desktop` + bundled `apps/server` + `apps/web`)

- Package for verified target OS/architecture with signed distribution where applicable.
- Rebuild native `node-pty` addon for Electron's ABI; **`node:sqlite` requires zero native addon rebuild** on modern Node/Electron runtimes (verify target Electron embedded Node version before shipping).
- Verify Orbit brand icons (`assets/{prod,dev,nightly}`, `apps/desktop/resources/dmg/*`) and clean startup/shutdown before release.

## Central Control Plane (`apps/api` + `apps/web` SPA)

- VPS with **Docker Compose**:
  - **Caddy** (TLS / HTTPS reverse proxy, serving static `apps/web` SPA and proxying `/api` + `/api/v1/realtime` to `apps/api`)
  - **`apps/api`** (Node `>= 24`, 100% Effect HTTP/WS server)
  - **PostgreSQL** on private Docker network (`@effect/sql-pg`)
  - **Private S3-compatible object storage** (readiness evidence & uploads)
- Initial sizing: 2–4 vCPU, 4–8 GB RAM, 60–80 GB SSD (subject to load test).
- Secrets via protected environment variables only; no default production passwords.
- Explicit forward-only migrations, `/health` and `/health/ready` checks, automated encrypted backups, and tested restore drills.
- Local coding agents always run on developer machines — never on the VPS.

## Release gate

Installable desktop build, green `vp run check` / `vp test run` / `vp run build`, security checks, recovery tests, and measured benchmark evidence.
