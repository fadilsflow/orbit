# Product scope

Two integrated experiences: a **terminal-first developer ADE** (Orca-inspired) and a **management control center**.

- **Desktop & Local ADE:** project/repository selection, **Projects → Sessions sidebar**, **real PTY split terminals** (`node-pty` + `@xterm/xterm` with WebGL fallback), presets to launch official coding-agent CLIs (`shell`, `claude`, `codex`, `opencode`, or custom command) directly in terminals, parallel sessions, Git status/diff/worktrees, scrollback persistence, session notes, and next action.
- **Shared Control Center:** workspaces, projects, members, tasks (list/Kanban, checklist, assignment, deadline), session-task links, progress, blockers, decisions, readiness evidence/review, activity, deployment registry, and basic HTTP monitoring.
- **Web:** supports management visibility without local execution (and connects to local `@orbit/server` during local dev).
- **Navigation:** Settings replace main sidebar and return to the previous context.
- **Metrics:** separate reported progress, completed-task ratio, and verified applicable readiness ratio; display `N/A` for zero denominator.
- **Explicitly out of scope / removed:** **custom Chat UI**, structured provider SDK adapters/JSON-RPC chat parsers, remote shell execution, autonomous orchestration, full code editor, custom models, CI/CD engine, marketplace, mobile apps, billing, and enterprise SSO.
- **Acceptance:** real repositories and official CLI agents running in PTY splits, concurrent projects/worktrees, persistent session history, shared task association, owner visibility without private content, fail-closed backend authorization, and reproducible evaluation.
