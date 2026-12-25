# Native ADE design system

Use Rune, Rune Kit, and Anomaly's shared `anomaly-rune-ui` layer with the shared theme, density profiles, and motion grammar. Keep controls compact and preserve visible keyboard focus, accessible names, and reduced-motion preferences. Settings uses `SettingsShell` with `SettingsRow`/`SettingsSection`/`Segmented`; shortcuts use `ShortcutRecorder`; permissions use `PermissionChecklist`; overlays use `ModalSheet`, `Picker`, `CommandPalette`, and `ActionMenu`; empty/status surfaces use `EmptyState`, `Callout`, and `StatusPill`. The workspace shell uses Rune Kit `SplitView`, `Toolbar`, `Sidebar`, and `SidebarRow`.

- Render terminal output through Rune's terminal grid. The workspace has recursive splits, draggable dividers, and pane actions for rename, split, maximize, and close.
- Use the Git drawer for scoped status, staging, read-only diffs, and worktree selection and removal.
- Follow the [Tasks reference](../RAXZA-Orbit-Tasks-v6.html) for list and board, filters beside search, custom workflow states, and the task detail sheet.
- Open Settings in its own sidebar context and restore the previous workspace on return.

## Agent Chat

- The Chat view sits beside Terminal, Tasks, and Control Center and uses the same sidebar session list. Mirror the Troupe timeline in a centered reading column (768 pt): user bubbles with copy/edit actions; a per-turn activity disclosure (`Working…` / `Worked for Ns` with `+N −M` and `needs attention`) wrapping work-run groups summarized like `Thought 2 times, ran 1 command`; consolidated `Thought` groups that auto-open while streaming; compact tool rows with kind icons, human verbs, diff stats, inline edit diff blocks and expandable results; the final assistant reply outside the activity with copy/retry actions; a collapsible Plan panel with priority pills and completion counts; and a jump-to-latest control when the reader scrolls away.
- Compose in the Troupe-style tray: auto-growing `TextArea` (Enter submits, Shift+Enter newlines), slash-command and `@` file-mention completion menus with Up/Down/Enter/Tab navigation, queued prompt panel while a turn runs, model/mode/config chips, a context-window indicator with usage details and optional compact action, and a foot row with the checkout/worktree/branch. Embed approval, failed-turn, and stopped-chat docks at the top of the composer card; approvals use grouped allow/others/reject controls with a cancel-request fallback.
- Empty chats use the start hero (`What should we do in {project}?`) and no-project state offers every installed coding agent. Keep chat shells consistent with workspace surfaces: shared radii, type ramp, focus rings, reduced motion, and keyboard-reachable controls.

## Unified session sidebar

See the [sidebar reference](../orbit-unified-sidebar.html).

- Use the existing SQLite-backed session model and provider lifecycle observations. Flat recents sort by `last_used_at`. project grouping changes presentation only and keeps stable project/session IDs.
- Rows contain the project appearance (or initials fallback), one-line title, provider mark, and a compact lifecycle indicator. Worktree path, branch, task, and management actions stay in session details or context menus.
- Filters compose: all sessions, group by project, a selected project, and active sessions. Search matches session title and project name.
- Running, waiting/approval, and failed states come from real runtime/provider events. Idle/completed states have no persistent marker; unknown and disconnected states remain explicitly represented by the underlying session state and details.
- Persist sidebar width/collapse and view preferences in the existing ADE preference record. Respect reduced motion and keyboard focus.
