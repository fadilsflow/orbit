import * as Schema from "effect/Schema";
import {
  AgentActivity,
  SplitLayoutNode,
  TerminalAgent,
  TerminalResume,
  TerminalSession,
} from "./domain.ts";
export { TerminalAgent } from "./domain.ts";

export const projectIcons = [
  "folder",
  "code",
  "terminal",
  "branch",
  "globe",
  "rocket",
  "box",
] as const;
export const ProjectAppearance = Schema.Union([
  Schema.Struct({ kind: Schema.Literal("icon"), value: Schema.Literals(projectIcons) }),
  Schema.Struct({ kind: Schema.Literal("emoji"), value: Schema.String }),
  Schema.Struct({ kind: Schema.Literal("github"), value: Schema.String }),
  Schema.Struct({ kind: Schema.Literal("letters"), value: Schema.String }),
]);
export type ProjectAppearance = typeof ProjectAppearance.Type;

export const LocalProject = Schema.Struct({
  id: Schema.String,
  name: Schema.String,
  repoPath: Schema.String,
  createdAt: Schema.String,
  pinned: Schema.Boolean,
  archived: Schema.Boolean,
  position: Schema.Number,
  appearance: Schema.optional(ProjectAppearance),
});
export type LocalProject = typeof LocalProject.Type;
export const ProjectPatch = Schema.Struct({
  appearance: Schema.optional(ProjectAppearance),
  name: Schema.optional(Schema.String),
  pinned: Schema.optional(Schema.Boolean),
  archived: Schema.optional(Schema.Boolean),
  position: Schema.optional(Schema.Number),
});
export const NativeSessionSource = Schema.Literals(["assigned", "detected", "manual"]);
export type NativeSessionSource = typeof NativeSessionSource.Type;

export const LocalSession = Schema.Struct({
  ...TerminalSession.fields,
  detectedAgent: Schema.optional(TerminalAgent),
  agentActivity: Schema.optional(Schema.NullOr(AgentActivity)),
  resume: Schema.optional(TerminalResume),
  isAgentSession: Schema.optional(Schema.Boolean),
  archived: Schema.optional(Schema.Boolean),
  lastUsedAt: Schema.optional(Schema.String),
  nativeSessionId: Schema.optional(Schema.NullOr(Schema.String)),
  nativeSessionSource: Schema.optional(Schema.NullOr(NativeSessionSource)),
  pinned: Schema.Boolean,
  position: Schema.Number,
  notes: Schema.String,
  nextAction: Schema.String,
  error: Schema.NullOr(Schema.String),
  revision: Schema.Number,
  titleMode: Schema.optional(Schema.Literals(["default", "manual", "prompt"])),
});
export type LocalSession = typeof LocalSession.Type;
export const TerminalHookEvent = Schema.Struct({
  sessionId: Schema.String,
  token: Schema.String,
  title: Schema.optional(Schema.String),
  activity: Schema.optional(Schema.NullOr(AgentActivity)),
  provider: Schema.optional(Schema.Literals(["claude", "antigravity"])),
  cwd: Schema.optional(Schema.String),
  nativeSessionId: Schema.optional(Schema.String),
});
export const SessionPatch = Schema.Struct({
  title: Schema.optional(Schema.String),
  pinned: Schema.optional(Schema.Boolean),
  position: Schema.optional(Schema.Number),
  linkedTaskId: Schema.optional(Schema.NullOr(Schema.String)),
  notes: Schema.optional(Schema.String),
  nextAction: Schema.optional(Schema.String),
  archived: Schema.optional(Schema.Boolean),
  nativeSessionId: Schema.optional(Schema.NullOr(Schema.String)),
  lastUsedAt: Schema.optional(Schema.String),
});
export const Worktree = Schema.Struct({
  path: Schema.String,
  branch: Schema.NullOr(Schema.String),
  primary: Schema.Boolean,
  detached: Schema.Boolean,
  locked: Schema.Boolean,
});
export type Worktree = typeof Worktree.Type;
export const CreateWorktree = Schema.Struct({
  name: Schema.String,
  base: Schema.optional(Schema.String),
});
export const GitFile = Schema.Struct({
  path: Schema.String,
  index: Schema.String,
  worktree: Schema.String,
});
export const GitStatus = Schema.Struct({
  repository: Schema.Boolean,
  branch: Schema.NullOr(Schema.String),
  files: Schema.Array(GitFile),
  worktrees: Schema.Array(Worktree),
});
export type GitStatus = typeof GitStatus.Type;
export const GitTarget = Schema.Struct({ path: Schema.optional(Schema.String) });
export const GitFileTarget = Schema.Struct({
  ...GitTarget.fields,
  file: Schema.String,
  staged: Schema.Boolean,
});
export const GitDiff = Schema.Struct({ text: Schema.String });
const TerminalTab = Schema.Struct({
  id: Schema.String,
  customTitle: Schema.optional(Schema.Literal(true)),
  title: Schema.optional(Schema.String),
  root: SplitLayoutNode,
  focus: Schema.NullOr(Schema.String),
});
export type TerminalTab = typeof TerminalTab.Type;

export const Layout = Schema.Struct({
  root: Schema.NullOr(SplitLayoutNode),
  focus: Schema.NullOr(Schema.String),
  tabs: Schema.optional(
    Schema.Struct({
      activeId: Schema.String,
      activeTitle: Schema.optional(Schema.String),
      activeCustomTitle: Schema.optional(Schema.Literal(true)),
      activeIndex: Schema.Number,
      parked: Schema.Array(TerminalTab),
    }),
  ),
});
export type Layout = typeof Layout.Type;

export const QuickCommand = Schema.Struct({
  id: Schema.String,
  projectId: Schema.NullOr(Schema.String),
  label: Schema.String,
  command: Schema.String,
});
export type QuickCommand = typeof QuickCommand.Type;
export const QuickCommandInput = Schema.Struct({
  projectId: Schema.NullOr(Schema.String),
  label: Schema.String,
  command: Schema.String,
});

export const presetLabels = {
  shell: "Shell",
  codex: "Codex",
  claude: "Claude Code",
  antigravity: "Antigravity",
  opencode: "OpenCode",
  custom: "Custom",
} as const;

export const presets = ["shell", "claude", "codex", "antigravity", "opencode", "custom"] as const;
export const LaunchConfig = Schema.Struct({
  executable: Schema.String,
  args: Schema.Array(Schema.String),
});
export const shortcutDefaults = {
  palette: "Mod+K",
  newSession: "Mod+T",
  search: "Mod+F",
  splitRight: "Mod+D",
  splitDown: "Mod+Shift+D",
  nextPane: "Mod+]",
  previousPane: "Mod+[",
  maximize: "Mod+Shift+Enter",
  closePane: "Mod+W",
  nextTab: "Mod+Shift+]",
  previousTab: "Mod+Shift+[",
  workspaceBack: "Mod+Alt+ArrowLeft",
  workspaceForward: "Mod+Alt+ArrowRight",
  recentTab: "Ctrl+Tab",
  renameTab: "Mod+R",
  sidebar: "Mod+B",
  git: "Mod+Shift+G",
  settings: "Mod+,",
} as const;
export type ShortcutAction = keyof typeof shortcutDefaults;
export const Preferences = Schema.Struct({
  theme: Schema.Literals(["system", "dark", "light"]),
  fontFamily: Schema.String,
  fontSize: Schema.Number,
  lineHeight: Schema.Number,
  scrollback: Schema.Number,
  webgl: Schema.Boolean,
  sidebarWidth: Schema.Number,
  sidebarCollapsed: Schema.Boolean,
  gitOpen: Schema.Boolean,
  activeProjectId: Schema.NullOr(Schema.String),
  activeWorktreePath: Schema.optional(Schema.NullOr(Schema.String)),
  presets: Schema.Struct({
    shell: LaunchConfig,
    claude: LaunchConfig,
    codex: LaunchConfig,
    antigravity: LaunchConfig,
    opencode: LaunchConfig,
    custom: LaunchConfig,
  }),
  shortcuts: Schema.Record(Schema.String, Schema.String),
});
export type Preferences = typeof Preferences.Type;
export const defaultPreferences: Preferences = {
  theme: "light",
  fontFamily: "JetBrains Mono, Menlo, monospace",
  fontSize: 15,
  lineHeight: 1,
  scrollback: 5000,
  webgl: true,
  sidebarWidth: 288,
  sidebarCollapsed: false,
  gitOpen: false,
  activeProjectId: null,
  presets: {
    shell: { executable: "", args: [] },
    claude: { executable: "", args: [] },
    codex: { executable: "", args: [] },
    antigravity: { executable: "", args: [] },
    opencode: { executable: "", args: [] },
    custom: { executable: "", args: [] },
  },
  shortcuts: shortcutDefaults,
};

export const AdeState = Schema.Struct({
  projects: Schema.Array(LocalProject),
  sessions: Schema.Array(LocalSession),
  commands: Schema.Array(QuickCommand),
  preferences: Preferences,
  dbPath: Schema.String,
  activePtys: Schema.Number,
  snapshotCount: Schema.Number,
  promptHookCommand: Schema.optional(Schema.String),
});
export type AdeState = typeof AdeState.Type;
export const Availability = Schema.Struct({
  available: Schema.Boolean,
  executable: Schema.String,
  resolved: Schema.NullOr(Schema.String),
});
export const Confirmation = Schema.Struct({ confirmed: Schema.Boolean });
export const WorktreeRemoval = Schema.Struct({ path: Schema.String, force: Schema.Boolean });
export const Success = Schema.Struct({ ok: Schema.Literal(true) });
