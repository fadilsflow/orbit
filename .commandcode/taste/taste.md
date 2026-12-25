# Taste

- Prefers reusing the framework's native/upstream components (Rune and shared UI library) over maintaining custom reimplementations; expects redundant custom code to be replaced and simplified rather than kept alongside the native path. Confidence: 0.7
- When refactoring UI onto native components, preserve the existing layout geometry and placement (fixed icon-only controls beside the sidebar toggle, left-aligned tabs, right-side icon rail) and keep sidebars clutter-free: no logo, app-name, or tagline/identity blocks, icon-only controls over text labels. Confidence: 0.65
- Wants UI surfaces sized by the shared Workspace density profile (row heights, radii, type sizes, Regular-size buttons/controls) rather than leftover small hardcoded dimensions; flags layouts as looking "too small" and sidebars that still show branding in narrow/compact contexts. Confidence: 0.6
- Expects feature work to be driven to completion: proactively implement, test, and iterate until the feature is fully functional rather than stopping at a plan or a partial implementation. Confidence: 0.65
