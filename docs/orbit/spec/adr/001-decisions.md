# Architecture decisions

## Native ADE

Rust and Rune own desktop rendering, local workspace operations, SQLite, and system PTYs. The ADE embeds its services in the desktop process. Existing SQLite data upgrades through additive migrations.

## Terminal-first execution

Orbit runs official provider CLIs directly inside PTYs and uses Rune to render their terminals. Structured agent chat is deferred. Orca and T3 Code serve as external UX and architecture references.

## Agent Sessions and Tasks

Use one persisted Agent Session record across the sidebar, Tasks, and history. Tasks can link several Agent Sessions, and generic shells remain distinct. Worktrees are optional. Agent exit leaves task status unchanged. Warn when concurrent agents share a working directory.

Resume an agent conversation using its recorded provider ID. Surface a failed resume without starting another conversation.

## Shared control plane

Keep shared schemas, project metrics, and fail-closed RBAC in pure Effect modules. The planned central services use PostgreSQL and a management web client. Sync only allowlisted metadata from the native ADE.
