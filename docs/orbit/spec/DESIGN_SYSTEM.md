# Design system — Base UI + shadcn/ui patterns

## Principles

Use **`@base-ui/react`** + **shadcn/ui** composition patterns inside **`packages/ui`** (`@orbit/ui`). Focus the ADE layout on **Orca-inspired terminal ergonomics**: compact dark/light chrome, collapsible **Projects → Sessions sidebar**, and fast **split terminal panes**. Avoid custom chat bubbles, decorative gradients, excessive cards, or redundant wrappers.

## Shared package (`packages/ui`)

- `src/styles.css` — Tailwind v4 `@theme` semantic tokens (`canvas`, `surface`, `surface-elevated`, `border`, `foreground`, `muted`, `accent`, `success`, `warning`, `danger`, fonts).
- `src/cn.ts` — `clsx` + `tailwind-merge` class helper.
- `src/button.tsx` — Base UI + `class-variance-authority` primitive (expand on demand with dialogs, menus, inputs, tabs, tooltips, switches, popovers).
- Keep `packages/ui` completely free of native modules, database clients, Electron APIs, or business services.

## Feature mapping

| Feature                      | Preferred composition                                                                                                                                                                                                                                                                                        |
| ---------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| App shell & sidebar          | Collapsible **Projects → Sessions** tree, status dot, quick-launch menu, search filter, dedicated Settings sidebar                                                                                                                                                                                           |
| Split terminal workspace     | Recursive `SplitLayoutNode` tree, pointer-drag resize divider, pane header (title, preset, branch, split right/down, maximize, close); **`@xterm/xterm` (WebGL)** owns terminal rendering                                                                                                                    |
| Source control & files       | `@pierre/diffs` + `@pierre/trees`                                                                                                                                                                                                                                                                            |
| Tasks & Kanban               | Faithful reproduction of `docs/orbit/RAXZA-Orbit-Tasks-v6.html` using VS Code Dark Modern tokens, Base UI popovers/dialogs, List & Board views, custom workflow states, wide two-column task sheet, nested filter menu + search grouped immediately left of List/Board, no counts/dashboard cards/extra tabs |
| Notes, decisions & readiness | `@tiptap/react`, checkbox, switch, select, field validation, progress                                                                                                                                                                                                                                        |
| Feedback                     | Status pills, toast/banner, skeleton, empty state, alert                                                                                                                                                                                                                                                     |

## Theme & interaction rules

- Semantic CSS variables only (no scattered hardcoded hex colors in app views).
- Support dark/light/system themes, compact spacing, visible focus rings, keyboard shortcuts (split right/down, next/prev pane, new session, search in terminal `Cmd/Ctrl+F`, close pane), accessible names, focus restoration, and reduced motion.
- Keep fonts clean (`Inter` UI + `JetBrains Mono` terminal/metrics).
- **Keep high-frequency terminal output strictly outside React state** (`xterm.write()` directly on the instance).
- Sanitize any rendered markdown/HTML outside terminals.
