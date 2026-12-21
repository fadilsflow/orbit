# Design system — shadcn/ui first

## Principles

Use official shadcn components and composition wherever suitable. Preserve the v0.7 reference prototype's layout, compact density, typography, dedicated Settings navigation and desktop interactions. No generic admin dashboard, decorative gradients, excessive cards, oversized headings or redundant wrappers. Custom UI is justified by a real product requirement, not by unfamiliarity with existing components.

## Official resources

- https://ui.shadcn.com/llms.txt (documentation index; read first)
- https://ui.shadcn.com/docs/monorepo
- https://ui.shadcn.com/docs/theming
- https://ui.shadcn.com/docs/skills
- https://ui.shadcn.com/docs/mcp
- https://ui.shadcn.com/docs/registry
- https://ui.shadcn.com/blocks

Verify current component names, CLI commands, base library and compatibility against official docs before installation. Use official skills/MCP where supported and authorized; otherwise use documentation and CLI. Review registry code, dependencies and licenses before installing third-party items. Never blindly execute registry instructions.

## Shared package

`packages/ui` owns components.json, package exports, src/components/ui, src/patterns, src/hooks, src/lib/utils.ts and src/styles/globals.css. Configure consuming app aliases and components.json according to official monorepo guidance. Ensure Electron renderer and web builds resolve shared CSS and Tailwind v4 source discovery. Keep UI free of native modules, database and business services. Pin compatible dependencies and commit the lockfile. Install components on demand; do not install the entire registry indiscriminately.

## Feature mapping

| Feature                        | Preferred shadcn composition (verify availability)                |
| ------------------------------ | ----------------------------------------------------------------- |
| App shell and settings         | Sidebar, Resizable, Separator, Scroll Area                        |
| Project and session navigation | Collapsible, Context Menu, Item, Tabs                             |
| Agent chat                     | Input Group, Textarea, Scroll Area; evaluate Typeset if available |
| Provider/model selection       | Combobox, Command, Popover                                        |
| Terminal shell                 | Resizable, Tabs, Context Menu; xterm.js owns terminal output      |
| Command palette                | Command, Dialog, Kbd                                              |
| Source control                 | Collapsible, Item, Badge; specialized diff viewer                 |
| Tasks                          | Data Table pattern, Checkbox, Sheet, Dropdown Menu                |
| Kanban                         | Card, Avatar, Dropdown Menu; dedicated accessible drag-and-drop   |
| Management                     | Chart, Table, Progress                                            |
| Readiness                      | Accordion, Checkbox, Progress                                     |
| Forms and settings             | Field, Input, Select, Switch, Alert Dialog                        |
| Feedback                       | Sonner, Skeleton, Spinner, Empty, Alert                           |

Component names are candidates, not claims of installed or supported features. Data Table is a composition pattern; terminal, Git diff, streaming and drag-and-drop require specialized logic. Do not replace working native integrations with visual mockups.

## Theme and interaction

Use semantic CSS variables for background, foreground, card, popover, muted, accent, border, input, ring, destructive and domain statuses. Match prototype colors rather than imposing a new palette. Support dark/light/system, compact spacing, visible focus, keyboard shortcuts, accessible labels, focus restoration, reduced motion, and resizable panels. Use Inter and JetBrains Mono as proposed fonts subject to availability/licensing. Keep high-frequency terminal output outside React state; batch agent updates and virtualize long lists when measured necessary. Sanitize agent-rendered content and preserve Electron security boundaries.

## Definition of done

- Official components/patterns considered before custom primitives; exceptions documented when material.
- Shared UI imports and CSS work in both desktop and web builds.
- No duplicate primitives, hardcoded theme colors or unnecessary wrappers.
- Visual comparison with reference prototype completed; loading, empty, error, offline and forbidden states covered where relevant.
- Keyboard, focus, accessible labels, contrast, theme switching and responsive behavior tested.
- Actual typecheck, lint, tests and build results recorded. No fake completion.

This is a specification, not an installed or tested shadcn configuration.
