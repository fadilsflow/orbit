# Deployment

## Native macOS ADE

Run `apps/ade/package-macos.sh` on Apple Silicon. It builds the locked Cargo release without diagnostics, generates the app icon, and verifies the ad-hoc signature on `dist/Orbit.app`. Signing for distribution and notarization are pending.

## Central Control Plane (planned)

Deploy the central API behind Caddy with TLS and same-origin routing for the management SPA. Keep PostgreSQL on a private network and use private S3-compatible object storage for evidence and uploads.

Use protected environment variables for secrets and encrypted backups with tested restores. Health and readiness checks cover central services. Coding agents execute on developer machines.
