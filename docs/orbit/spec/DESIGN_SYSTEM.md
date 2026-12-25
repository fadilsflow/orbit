# Native ADE design system

Use Rune, Rune Kit, and Anomaly's shared `anomaly-rune-ui` layer with the shared theme, density profiles, and motion grammar. Keep controls compact and preserve visible keyboard focus, accessible names, and reduced-motion preferences. Settings uses `SettingsShell` with `SettingsRow`/`SettingsSection`/`Segmented`; shortcuts use `ShortcutRecorder`; permissions use `PermissionChecklist`; overlays use `ModalSheet`, `Picker`, `CommandPalette`, and `ActionMenu`; empty/status surfaces use `EmptyState`, `Callout`, and `StatusPill`. The workspace shell uses Rune Kit `SplitView`, `Toolbar`, `Sidebar`, and `SidebarRow`.

- Render terminal output through Rune's terminal grid. The workspace has recursive splits, draggable dividers, and pane actions for rename, split, maximize, and close.
- Use the Git drawer for scoped status, staging, read-only diffs, and worktree selection and removal.
- Follow the [Tasks reference](../RAXZA-Orbit-Tasks-v6.html) for list and board, filters beside search, custom workflow states, and the task detail sheet.
- Open Settings in its own sidebar context and restore the previous workspace on return.

## Unified session sidebar

See the [sidebar reference](../orbit-unified-sidebar.html).

- Use the existing SQLite-backed session model and provider lifecycle observations. Flat recents sort by `last_used_at`. project grouping changes presentation only and keeps stable project/session IDs.
- Rows contain the project appearance (or initials fallback), one-line title, provider mark, and a compact lifecycle indicator. Worktree path, branch, task, and management actions stay in session details or context menus.
- Filters compose: all sessions, group by project, a selected project, and active sessions. Search matches session title and project name.
- Running, waiting/approval, and failed states come from real runtime/provider events. Idle/completed states have no persistent marker; unknown and disconnected states remain explicitly represented by the underlying session state and details.
- Persist sidebar width/collapse and view preferences in the existing ADE preference record. Respect reduced motion and keyboard focus.
