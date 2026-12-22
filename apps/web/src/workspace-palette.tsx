import {
  presets,
  type GitStatus,
  type LocalProject,
  type LocalSession,
  type QuickCommand,
  type ShortcutAction,
} from "@orbit/contracts/ade";
import type { TerminalPreset } from "@orbit/contracts/domain";
import {
  ArrowLeft,
  ArrowRight,
  CircleHelp,
  Folder,
  FolderGit2,
  GitBranch,
  GitFork,
  PanelLeft,
  Plus,
  Settings2,
  SplitSquareHorizontal,
  Zap,
} from "lucide-react";
import { PresetIcon, presetName, sessionPreset } from "./chrome.tsx";
import type { PaletteItem } from "./palette.tsx";
import type { Overlay } from "./workspace-dialogs.tsx";

export function workspacePalette({
  projects,
  sessions,
  repositories,
  commands,
  hasTerminal,
  canBack,
  canForward,
  requestResume,
  select,
  setOverlay,
  keys,
  actions,
  theme,
  openSettings,
  showSession,
  toggleTheme,
  launchPreset,
}: {
  projects: ReadonlyArray<LocalProject>;
  sessions: ReadonlyArray<LocalSession>;
  repositories: Readonly<Record<string, GitStatus>>;
  commands: ReadonlyArray<QuickCommand>;
  hasTerminal: boolean;
  canBack: boolean;
  canForward: boolean;
  requestResume: (preset: "codex" | "antigravity") => void;
  select: (id: string, path: string | null) => void;
  setOverlay: (overlay: Overlay) => void;
  keys: (action: ShortcutAction) => string;
  actions: Record<ShortcutAction, () => void>;
  theme: "dark" | "light";
  openSettings: () => void;
  showSession: (session: LocalSession) => void;
  toggleTheme: () => void;
  launchPreset: (preset: TerminalPreset) => void;
}): ReadonlyArray<PaletteItem> {
  return [
    {
      id: "add",
      group: "Workspace",
      label: "Add project",
      icon: <FolderGit2 />,
      run: () => setOverlay({ type: "project" }),
    },
    {
      id: "settings",
      group: "Workspace",
      label: "Open Settings",
      keys: keys("settings"),
      icon: <Settings2 />,
      run: openSettings,
    },
    {
      id: "sidebar",
      group: "Workspace",
      label: "Toggle sidebar",
      icon: <PanelLeft />,
      keys: keys("sidebar"),
      run: actions.sidebar,
    },
    {
      id: "git",
      group: "Workspace",
      label: "Toggle source control",
      icon: <GitBranch />,
      keys: keys("git"),
      run: actions.git,
    },
    {
      id: "theme",
      group: "Workspace",
      label: "Switch to " + (theme === "dark" ? "light" : "dark") + " theme",
      icon: <CircleHelp />,
      run: toggleTheme,
    },
    ...projects
      .filter((item) => !item.archived)
      .map((item) => ({
        id: item.id,
        group: "Projects",
        label: item.name,
        detail: item.repoPath,
        icon: <Folder />,
        run: () => select(item.id, null),
      })),
    ...projects
      .filter((item) => !item.archived)
      .flatMap((item) =>
        (repositories[item.id]?.worktrees ?? [])
          .filter((tree) => tree.path !== item.repoPath)
          .map((tree) => ({
            id: item.id + tree.path,
            group: "Worktrees",
            label: tree.branch ?? tree.path,
            detail: item.name,
            icon: <GitFork />,
            run: () => select(item.id, tree.path),
          })),
      ),
    ...sessions
      .filter((item) => projects.some((parent) => parent.id === item.projectId && !parent.archived))
      .map((item) => ({
        id: item.id,
        group: "Sessions",
        label: item.title,
        detail: [presetName[sessionPreset(item)], item.branch].filter(Boolean).join(" · "),
        icon: <PresetIcon preset={sessionPreset(item)} />,
        run: () => showSession(item),
      })),
    ...(
      [
        { id: "workspaceBack", available: canBack, label: "Go back", icon: <ArrowLeft /> },
        {
          id: "workspaceForward",
          available: canForward,
          label: "Go forward",
          icon: <ArrowRight />,
        },
      ] as const
    )
      .filter((action) => action.available)
      .map(({ id, label, icon }) => ({
        id,
        group: "Workspace",
        label,
        icon,
        keys: keys(id),
        run: actions[id],
      })),
    ...(["codex", "antigravity"] as const).map((preset) => ({
      id: "resume-" + preset,
      group: "Launch",
      label: "Resume " + presetName[preset],
      icon: <PresetIcon preset={preset} />,
      run: () => requestResume(preset),
    })),
    ...presets.map((preset) => ({
      id: preset,
      group: "Launch",
      label: "Launch " + presetName[preset],
      icon: <PresetIcon preset={preset} />,
      run: () => launchPreset(preset),
    })),
    ...(hasTerminal
      ? (
          [
            "splitRight",
            "splitDown",
            "maximize",
            "closePane",
            "renameTab",
            "search",
            "nextPane",
            "previousPane",
          ] as const
        ).map((action, index) => ({
          id: action,
          group: "Terminal",
          label:
            [
              "Split right",
              "Split down",
              "Maximize / restore pane",
              "Close pane",
              "Rename terminal tab",
              "Find in terminal",
              "Next pane",
              "Previous pane",
            ][index] ?? action,
          icon: <SplitSquareHorizontal />,
          keys: keys(action),
          run: actions[action],
        }))
      : []),
    ...commands.map((command) => ({
      id: command.id,
      group: "Quick commands",
      label: command.label,
      icon: <Zap />,
      run: () => setOverlay({ type: "run", command }),
    })),
    {
      id: "new-quick",
      group: "Quick commands",
      label: "New quick command",
      icon: <Plus />,
      run: () => setOverlay({ type: "quick" }),
    },
  ];
}
