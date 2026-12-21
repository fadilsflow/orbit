# Design system — Base UI + shadcn/ui patterns

## Principles

Use **`@base-ui/react`** + **shadcn/ui** composition patterns inside **`packages/ui`** (`@orbit/ui`). Preserve the compact desktop density, typography, dedicated Settings navigation, and dark/light aesthetics of [reference-prototype.html](../reference-prototype.html). Avoid generic admin dashboards, decorative gradients, excessive cards, oversized headings, or redundant wrappers.

Do **not** mix incompatible primitive libraries (standardize on `@base-ui/react`, matching the lean Orbit & `t3code` frontend stack).

## Shared package (`packages/ui`)

- `src/styles.css` — Tailwind v4 `@theme` semantic tokens (`canvas`, `surface`, `surface-elevated`, `border`, `foreground`, `muted`, `accent`, `success`, `warning`, `danger`, fonts).
- `src/cn.ts` — `clsx` + `tailwind-merge` class helper.
- `src/button.tsx` — Base UI + `class-variance-authority` primitive (expand on demand with dialogs, menus, tabs, switches, inputs, selects, tooltips, popovers, etc.).
- Keep `packages/ui` completely free of native modules, database clients, Electron APIs, or business services.

## Feature mapping

| Feature                      | Preferred composition                                                     |
| ---------------------------- | ------------------------------------------------------------------------- |
| App shell & settings         | Resizable panels, separator, scroll area, dedicated Settings sidebar      |
| Project & session navigation | Collapsible tree, context menu, tabs                                      |
| Agent chat & composer        | Input group, textarea, scroll area, `@tiptap/react` where rich text helps |
| Provider/model selection     | Combobox, command dialog, popover                                         |
| Terminal shell               | Resizable splits, tabs, context menu; `xterm.js` owns terminal output     |
| Source control & files       | `@pierre/diffs` + `@pierre/trees`                                         |
| Tasks & Kanban               | `@tanstack/react-table` / list + `@dnd-kit/*` accessible drag-and-drop    |
| Readiness & forms            | Accordion, checkbox, switch, select, field validation, progress           |
| Feedback                     | Toast/status banners, skeleton, spinner, empty state, alert               |

## Theme & interaction rules

- Semantic CSS variables only (no scattered hardcoded hex colors in app views).
- Support dark/light/system themes, compact spacing, visible focus rings, keyboard shortcuts, accessible names, focus restoration, and reduced motion.
- Keep fonts clean (`Inter` UI + `JetBrains Mono` code/metrics).
- Keep high-frequency terminal output outside React state; batch agent stream updates and virtualize long lists when measured necessary.
- Sanitize all agent-rendered markdown/HTML content before rendering.

## Definition of done

- Shared primitives live in `packages/ui` and compile cleanly in `apps/web` and `apps/desktop`.
- Loading, empty, error, offline, and forbidden states covered where relevant.
- Keyboard, focus, contrast, theme switching, and narrow-viewport layouts verified.
- `vp run check`, `vp test run`, and `vp run build` pass cleanly.
