# Deployment

Desktop packaged for verified target OS/architecture, native ABI rebuilt, signed distribution where applicable. VPS Docker Compose: Caddy HTTPS, web SPA, Bun Hono API, PostgreSQL private network, private S3-compatible storage. Initial sizing 2–4 vCPU/4–8GB RAM/60–80GB SSD subject to load test. Secrets via protected environment, no production default passwords, explicit migrations, liveness/readiness, protected backups and tested restore. Local agents run on developer devices. Release gate installable build, security checks, recovery and benchmark evidence.
