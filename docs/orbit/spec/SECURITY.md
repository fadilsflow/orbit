# Security

## Authentication & sessions (Effect-managed, no external Clerk dependency)

- Orbit ships with **no third-party Clerk / T3 Connect relay dependency**.
- **Central API (`apps/api`):** web uses secure `HttpOnly` / `SameSite` cookies; desktop uses system browser + PKCE/state + single-use code exchange and revocation. OS-backed secure storage only on desktop (disable insecure Linux fallback). Email verification/recovery, device registration/revocation; MFA proposed P1.
- **Native local ADE (`apps/ade`).** Runs the UI and local workspace services in the same process. The native ADE uses no HTTP or WebSocket listener. SQLite and provider hook files use user-private filesystem permissions. Project and worktree operations revalidate their registered scope before touching the checkout.
- **Legacy local ADE (`apps/server`).** Binds strictly to `127.0.0.1` by default. Both local runtimes coordinate exclusive ownership of the same workspace database.

## Authorization & RBAC (fail closed)

- Roles defined in `packages/contracts/src/permissions.ts`:
  - **Owner:** workspace governance, members, projects, tasks, readiness review, own local sessions.
  - **Admin:** members/roles/settings/projects, tasks, readiness review, own local sessions (cannot elevate above own authority, modify protected Owner role, or remove the last Owner).
  - **Manager:** scoped project planning, tasks, readiness review.
  - **Developer:** scoped tasks and own local execution.
  - **Viewer:** scoped read-only.
- Owner/Admin have workspace-wide shared visibility; Manager/Developer/Viewer require explicit project membership.
- **No role grants access to another user's private prompts, source code, or terminal control.**
- Permission registry uses `resource.action`; any missing role or unknown scope **denies by default** (`hasPermission` returns `false`).
- Server validates auth, membership, permission, and resource scope on **every** HTTP request, WebSocket subscription, file URL, and sync event. Frontend guards are UX only.

## Desktop & runtime isolation

- Electron: `sandbox: true`, `contextIsolation: true`, `nodeIntegration: false`, CSP, restricted navigation, `setWindowOpenHandler(() => ({ action: "deny" }))`, strict IPC sender & payload validation, no raw IPC exposure.
- Sanitize all agent-rendered markdown/HTML before display.
- Agent sandbox presets are only trusted when enforced by the provider CLI/SDK; generic PTY shells carry the user's OS privileges. Minimize inherited environment variables.

## Network, data & audit

- TLS in production, CSRF/CORS protection, rate limiting, private object uploads (presigned URLs), redacted structured logs, and **SSRF network policy** for deployment HTTP health checks.
- Append-only `audit_logs` for sensitive mutations and denied actions (unauthenticated events may record null actor/workspace).
- Offline local execution remains OS-controlled; central revocation cannot erase local repositories. Shared mutations remain draft-only while offline and reauthorize on sync.
- No unresolved critical/high security findings before release.
