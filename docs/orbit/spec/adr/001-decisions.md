# Consolidated decisions

Accepted user choices: Electron and React for speed. Proposed engineering baseline: TypeScript monorepo; Node local runtime; Bun/Hono modular control plane; PostgreSQL + SQLite; typed IPC + MessagePort + REST + WSS; provider adapters; selective metadata sync and transactional outbox; fail-closed workspace/project policies; OS-backed credentials; shared React features; vertical slices; no remote shell or full offline CRUD. Technical spike can revise incompatible dependencies with documented rationale. Research methods remain proposed pending supervisor approval. No implementation or benchmark has been verified.

## UI-001 — Shadcn-first design system

Accepted: shadcn/ui as primary UI foundation. Proposed implementation: shared packages/ui, official CLI/registry discovery, semantic tokens, composition-first, official skills/MCP where supported. Prototype governs visual identity; specialized libraries remain for terminal, diff, drag-and-drop and streaming where necessary. Compatibility and accessibility must be verified in implementation.
