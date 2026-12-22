import { WorkspaceSidebar } from "./workspace-sidebar.tsx";
import { WorkspaceIcon } from "./workspace-icons.tsx";
import { effectiveShortcut, isMac, shortcutAction } from "./keybindings.ts";
import { TerminalTabs } from "./terminal-tabs.tsx";
import { useLocation, useNavigate } from "@tanstack/react-router";
import { ade, errorMessage } from "@orbit/client-runtime/ade";
import { type LocalSession, type QuickCommand, type ShortcutAction } from "@orbit/contracts/ade";
import type { SplitDirection, TerminalPreset } from "@orbit/contracts/domain";
import {
  activateTab,
  addTerminalTab,
  equalizeSplits,
  focusPane,
  movePane,
  movePaneToTab,
  renameTerminalTab,
  panes,
  removeTerminalSessions,
  reorderTerminalTab,
  terminalTabs,
  resizeSplit,
  splitPane,
  type PaneDrop,
} from "@orbit/contracts/layout";
import { Button } from "@orbit/ui/button";
import { FolderGit2, LayoutDashboard, SplitSquareHorizontal, X } from "lucide-react";
import { lazy, Suspense, useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import type { CSSProperties } from "react";
import orbitLogoUrl from "../../../assets/prod/logo.svg";
import { IconButton, isLive, StatusDot, shortcutLabel, formText } from "./chrome.tsx";
import { GitDrawer, type DiffSelection } from "./git-drawer.tsx";
import { CommandPalette } from "./palette.tsx";
import { ResizeHandle } from "./resize.tsx";
import { Settings, SettingsNavigation, type SettingsSection } from "./settings.tsx";
import { Sidebar } from "./sidebar.tsx";
import { TasksView } from "./tasks/tasks-view.tsx";

import type { TerminalViewAction, ViewRequest } from "./terminal-view.tsx";
import { emptyLayout, useGit, useWorkspace } from "./use-workspace.ts";
import {
  WorkspaceDialog,
  type LaunchRequest,
  type Overlay,
  type ZoomStep,
} from "./workspace-dialogs.tsx";

import {
  emptyHistory,
  historyDestination,
  visitWorkspace,
  workspaceKey,
} from "./workspace-history.ts";
import { workspaceMenus } from "./workspace-menus.tsx";
import { workspacePalette } from "./workspace-palette.tsx";

const SplitWorkspace = lazy(() =>
  import("./split-workspace.tsx").then((module) => ({ default: module.SplitWorkspace })),
);

function useMedia(query: string) {
  const [matches, setMatches] = useState(() => window.matchMedia(query).matches);
  useEffect(() => {
    const media = window.matchMedia(query);
    const change = () => setMatches(media.matches);
    change();
    media.addEventListener("change", change);
    return () => media.removeEventListener("change", change);
  }, [query]);
  return matches;
}

export function App() {
  const location = useLocation({ select: (value) => value.pathname });
  const navigate = useNavigate();
  const [notice, setNotice] = useState("");
  const report = useCallback((message: string) => setNotice(message), []);
  const model = useWorkspace(report);
  const {
    state,
    error,
    preferences,
    transport,
    connection,
    refresh,
    getLayout,
    updateLayout,
    savePreferences,
  } = model;
  const projects = state?.projects ?? [];
  const sessions = state?.sessions ?? [];
  const [selected, setSelected] = useState<string | null>(null);
  const [history, setHistory] = useState(emptyHistory);
  const historyFocus = useRef<string | null>(null);
  const previousFocus = useRef<{ scope: string | null; id: string | undefined } | undefined>(
    undefined,
  );
  const [tabToRename, setTabToRename] = useState<string | null>(null);
  const [maximize, setMaximize] = useState<string | null>(null);
  const [viewRequest, setViewRequest] = useState<ViewRequest | null>(null);
  const [overlay, setOverlay] = useState<Overlay | null>(null);
  const [palette, setPalette] = useState<string | null>(null);
  const [settingsReturn, setSettingsReturn] = useState<"/" | "/control" | "/projects" | "/tasks">(
    "/",
  );
  const [settingsSection, setSettingsSection] = useState<SettingsSection>("appearance");
  const [focusedTaskId, setFocusedTaskId] = useState<string | null>(null);
  const [mobileSidebar, setMobileSidebar] = useState(false);
  const [desktopFullscreen, setDesktopFullscreen] = useState(false);
  const [desktopZoom, setDesktopZoom] = useState(() => window.orbitDesktop?.getZoomFactor?.() ?? 1);
  const [pageZoom, setPageZoom] = useState(1);
  const [paneFontSizes, setPaneFontSizes] = useState<Partial<Record<string, number>>>({});
  useLayoutEffect(() => {
    document.documentElement.style.setProperty("--orbit-page-zoom", String(pageZoom));
    return () => {
      document.documentElement.style.removeProperty("--orbit-page-zoom");
    };
  }, [pageZoom]);
  const macTitlebar = window.orbitDesktop?.platform === "darwin";
  useEffect(() => {
    const desktop = window.orbitDesktop;
    if (!desktop || desktop.platform !== "darwin") return;
    let active = true;
    let lastZoom = -1;
    const syncChrome = (force = false) => {
      const nextZoom = desktop.getZoomFactor?.() ?? 1;
      if (!Number.isFinite(nextZoom) || nextZoom <= 0) return;
      if (!force && nextZoom === lastZoom) return;
      lastZoom = nextZoom;
      if (active) setDesktopZoom(nextZoom);
      void desktop.syncWindowChrome?.().then(
        (chrome) => {
          if (!active) return;
          setDesktopFullscreen(chrome.fullscreen);
          if (Number.isFinite(chrome.zoomFactor) && chrome.zoomFactor > 0) {
            lastZoom = chrome.zoomFactor;
            setDesktopZoom(chrome.zoomFactor);
          }
        },
        (cause: unknown) => {
          console.error("Could not sync window chrome", cause);
        },
      );
    };
    syncChrome(true);
    const onResize = () => syncChrome(false);
    window.addEventListener("resize", onResize);
    const unsubscribeFullscreen = desktop.onFullscreenChange?.((value) => {
      setDesktopFullscreen(value);
      syncChrome(true);
    });
    const unsubscribeZoom = desktop.onZoomChange?.((value) => {
      if (Number.isFinite(value) && value > 0) {
        lastZoom = value;
        setDesktopZoom(value);
      }
    });
    return () => {
      active = false;
      window.removeEventListener("resize", onResize);
      unsubscribeFullscreen?.();
      unsubscribeZoom?.();
    };
  }, []);
  const [diff, setDiff] = useState<DiffSelection | null>(null);
  const systemDark = useMedia("(prefers-color-scheme: dark)");
  const narrow = useMedia("(max-width: 740px)");
  const theme =
    preferences.theme === "system" ? (systemDark ? "dark" : "light") : preferences.theme;
  const project =
    projects.find(
      (item) => item.id === (selected ?? preferences.activeProjectId) && !item.archived,
    ) ?? projects.find((item) => !item.archived);
  const projectId = project?.id ?? null;
  const worktree =
    projectId && preferences.activeProjectId === projectId
      ? (preferences.activeWorktreePath ?? null)
      : null;
  const scope = projectId ? workspaceKey(projectId, worktree) : null;
  const loadedLayout = scope ? model.layouts[scope] : undefined;
  const layout = loadedLayout ?? emptyLayout;
  const tabs = terminalTabs(layout);
  const activeTab = layout.tabs?.activeId ?? "initial";
  const recentTabs = useRef(new Map<string, string>());
  const [mountedTabs, setMountedTabs] = useState<{
    scope: string | null;
    active: string;
    recent: string | null;
  }>();
  const warmTab =
    mountedTabs?.scope === scope
      ? mountedTabs.active === activeTab
        ? mountedTabs.recent
        : mountedTabs.active
      : null;
  useEffect(() => {
    setMountedTabs((old) =>
      old?.scope !== scope
        ? { scope, active: activeTab, recent: null }
        : old.active === activeTab
          ? old
          : { scope, active: activeTab, recent: old.active },
    );
  }, [scope, activeTab]);

  const layoutPanes = panes(layout.root);
  const maximizedPane = layoutPanes.some((pane) => pane.paneId === maximize) ? maximize : null;
  const focusedPane = layoutPanes.find((pane) => pane.paneId === layout.focus);
  const focusedSession = focusedPane
    ? sessions.find((item) => item.id === focusedPane.sessionId)
    : undefined;
  const git = useGit(projects, projectId, worktree);
  const validHistoryEntry = ({ projectId: id, path }: { projectId: string; path: string | null }) =>
    projects.some((item) => item.id === id && !item.archived) &&
    (!path || !git.registry[id] || git.registry[id].worktrees.some((tree) => tree.path === path));
  const back = historyDestination(history, -1, validHistoryEntry);
  const forward = historyDestination(history, 1, validHistoryEntry);
  const settings = location === "/settings";
  const control = location === "/control";
  const projectsView = location === "/projects";
  const tasksView = location === "/tasks";
  const overlayPage = settings || control || projectsView || tasksView;
  const activeSurface = control
    ? "control"
    : projectsView
      ? "projects"
      : tasksView
        ? "tasks"
        : "terminal";
  const commands = (state?.commands ?? []).filter(
    (command) => !command.projectId || command.projectId === projectId,
  );

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
  }, [theme]);
  useEffect(() => {
    if (projectId)
      void getLayout(projectId, worktree).catch((cause: unknown) => report(errorMessage(cause)));
  }, [projectId, worktree, getLayout, report]);

  function run(work: Promise<unknown>) {
    void work.catch((cause: unknown) => report(errorMessage(cause)));
  }
  function go(path: "/" | "/settings" | "/control" | "/projects" | "/tasks") {
    setMobileSidebar(false);
    run(navigate({ to: path }));
  }
  function openSettings() {
    setSettingsReturn(
      control ? "/control" : projectsView ? "/projects" : tasksView ? "/tasks" : "/",
    );
    go("/settings");
  }
  function toggleSidebar() {
    if (narrow) setMobileSidebar((old) => !old);
    else run(savePreferences({ sidebarCollapsed: !preferences.sidebarCollapsed }));
  }
  function toggleGit() {
    run(savePreferences({ gitOpen: !preferences.gitOpen }));
  }
  function activateWorkspace(id: string, path: string | null) {
    if (id !== projectId || path !== worktree) {
      setMaximize(null);
      setDiff(null);
    }
    setSelected(id);
    setMobileSidebar(false);
    if (preferences.activeProjectId !== id || (preferences.activeWorktreePath ?? null) !== path)
      run(savePreferences({ activeProjectId: id, activeWorktreePath: path }));
    if (overlayPage) go("/");
  }
  function select(id: string, path: string | null) {
    historyFocus.current = null;
    setHistory((old) =>
      visitWorkspace(old, projectId ? { projectId, path: worktree } : null, {
        projectId: id,
        path,
      }),
    );
    activateWorkspace(id, path);
  }
  function navigateWorkspace(destination: typeof back) {
    if (!destination) return;
    historyFocus.current = workspaceKey(destination.entry.projectId, destination.entry.path);
    setHistory((old) => ({ ...old, cursor: destination.index }));
    activateWorkspace(destination.entry.projectId, destination.entry.path);
  }
  const view = useCallback((session: LocalSession, action: TerminalViewAction) => {
    setViewRequest((previous) => ({ id: session.id, action, stamp: (previous?.stamp ?? 0) + 1 }));
  }, []);

  useEffect(() => {
    if (!scope || scope !== historyFocus.current || !loadedLayout || overlayPage) return;
    if (loadedLayout.root && !focusedSession) return;
    historyFocus.current = null;
    if (focusedSession) view(focusedSession, "focus");
  }, [scope, loadedLayout, overlayPage, focusedSession, view]);

  useEffect(() => {
    const previous = previousFocus.current;
    previousFocus.current = { scope, id: focusedSession?.id };
    if (!previous?.id || previous.scope !== scope || previous.id === focusedSession?.id) return;
    if (
      !overlayPage &&
      focusedSession &&
      document.activeElement === document.body &&
      sessions.some((item) => item.id === previous.id && item.status === "exited") &&
      !layoutPanes.some((pane) => pane.sessionId === previous.id)
    )
      view(focusedSession, "focus");
  }, [scope, focusedSession, sessions, layoutPanes, overlayPage, view]);

  function focus(id: string) {
    if (!projectId || id === layout.focus) return;
    const leaf = panes(layout.root).find((item) => item.paneId === id);
    if (!leaf) return;
    run(
      updateLayout(projectId, worktree, (old) => {
        if (old.focus === id || !panes(old.root).some((pane) => pane.paneId === id)) return old;
        return { ...old, focus: id };
      }),
    );
  }

  async function showSession(session: LocalSession) {
    select(session.projectId, session.worktreePath);
    setMaximize(null);
    await updateLayout(session.projectId, session.worktreePath, (old) => {
      for (const tab of terminalTabs(old)) {
        const pane = panes(tab.root).find((item) => item.sessionId === session.id);
        if (pane) {
          const previous = old.tabs?.activeId ?? "initial";
          if (previous !== tab.id)
            recentTabs.current.set(workspaceKey(session.projectId, session.worktreePath), previous);
          return { ...activateTab(old, tab.id), focus: pane.paneId };
        }
      }
      return addTerminalTab(old, crypto.randomUUID(), {
        type: "leaf",
        paneId: crypto.randomUUID(),
        sessionId: session.id,
      });
    });
    view(session, "focus");
  }

  async function launch(input: LaunchRequest) {
    const session = await ade.addSession({
      projectId: input.project.id,
      preset: input.preset,
      ...(input.title ? { title: input.title } : {}),
      command: input.command || null,
      worktreePath: input.path,
      ...(input.resume ? { resume: input.resume } : {}),
      ...(input.inheritFromSessionId ? { inheritFromSessionId: input.inheritFromSessionId } : {}),
    });
    await refresh();
    select(input.project.id, session.worktreePath);
    setMaximize(null);
    await updateLayout(input.project.id, session.worktreePath, (old) => {
      const leaf = { type: "leaf" as const, paneId: crypto.randomUUID(), sessionId: session.id };
      if (!input.direction || !old.root) {
        if (old.root)
          recentTabs.current.set(
            workspaceKey(input.project.id, session.worktreePath),
            old.tabs?.activeId ?? "initial",
          );
        return addTerminalTab(old, crypto.randomUUID(), leaf);
      }
      const target = input.target ?? old.focus;
      const tab = terminalTabs(old).find((tab) =>
        panes(tab.root).some((pane) => pane.paneId === target),
      );
      const current = tab ? activateTab(old, tab.id) : old;
      return {
        ...current,
        root: splitPane(current.root, target, leaf, input.direction, crypto.randomUUID()),
        focus: leaf.paneId,
      };
    });
    view(session, "focus");
  }

  function splitShell(id: string | null, direction: SplitDirection) {
    if (!project || !id) return;
    const pane = layoutPanes.find((item) => item.paneId === id);
    const session = sessions.find((item) => item.id === pane?.sessionId);
    if (!session) return;
    run(
      launch({
        project,
        path: session.worktreePath,
        preset: "shell",
        target: id,
        direction,
        inheritFromSessionId: session.id,
      }),
    );
  }

  function switchTab(id: string) {
    if (!projectId || id === activeTab) return;
    const next = tabs.find((tab) => tab.id === id);
    if (!next) return;
    const sessionId = panes(next.root).find((pane) => pane.paneId === next.focus)?.sessionId;
    const session = sessions.find((item) => item.id === sessionId);
    if (scope) recentTabs.current.set(scope, activeTab);
    setMaximize(null);
    run(
      updateLayout(projectId, worktree, (old) => activateTab(old, id)).then(() => {
        if (session) view(session, "focus");
      }),
    );
  }

  function moveTabFocus(step: -1 | 1, recent = false) {
    if (tabs.length < 2) return;
    const index = tabs.findIndex((tab) => tab.id === activeTab);
    const last = scope && recent ? recentTabs.current.get(scope) : undefined;
    const alternate = last && tabs.find((tab) => tab.id === last);
    const next = alternate || tabs[(index + step + tabs.length) % tabs.length];
    if (next) switchTab(next.id);
  }

  function requestLaunch(preset: TerminalPreset = "shell", preferred = project, path = worktree) {
    if (!preferred) {
      setOverlay({ type: "project" });
      return;
    }
    setOverlay({
      type: "launch",
      request: { project: preferred, path, preset },
      trees: git.registry[preferred.id]?.worktrees ?? [],
    });
  }
  function requestResume(preset: "codex" | "antigravity", source?: LocalSession) {
    const target = source ? projects.find((item) => item.id === source.projectId) : project;
    if (!target) {
      setOverlay({ type: "project" });
      return;
    }
    setOverlay({
      type: "resume",
      request: {
        project: target,
        path: source ? source.worktreePath : worktree,
        preset,
        ...(source ? { inheritFromSessionId: source.id } : {}),
        ...(source?.resume ? { resume: source.resume } : {}),
      },
    });
  }

  function launchPreset(preset: TerminalPreset) {
    if (!project || preset === "custom") {
      requestLaunch(preset);
      return;
    }
    run(launch({ project, path: worktree, preset }));
  }
  function closePane(id: string) {
    const leaf = layoutPanes.find((pane) => pane.paneId === id);
    const target = sessions.find((session) => session.id === leaf?.sessionId);
    if (target) requestClose(target);
  }
  function focusAdjacent(step: -1 | 1) {
    const next = focusPane(layout, step);
    if (!next) return;
    const leaf = panes(layout.root).find((item) => item.paneId === next);
    const session = sessions.find((item) => item.id === leaf?.sessionId);
    if (!session) return;
    if (maximizedPane) setMaximize(next);
    focus(next);
    view(session, "focus");
  }
  function dropPaneOnTab(paneId: string, destination: string | null) {
    if (!projectId || destination === activeTab) return;
    const pane = layoutPanes.find((item) => item.paneId === paneId);
    const session = sessions.find((item) => item.id === pane?.sessionId);
    if (!session) return;
    if (scope) recentTabs.current.set(scope, activeTab);
    setMaximize(null);
    run(
      updateLayout(projectId, worktree, (old) =>
        movePaneToTab(
          old,
          paneId,
          destination,
          crypto.randomUUID(),
          session.title,
          "horizontal",
          crypto.randomUUID(),
        ),
      ).then(() => view(session, "focus")),
    );
  }

  function dropPane(from: string, to: string, zone: PaneDrop) {
    if (!projectId || !panes(layout.root).some((item) => item.paneId === from)) return;
    run(
      updateLayout(projectId, worktree, (old) => ({
        ...old,
        root: movePane(old.root, from, to, zone, crypto.randomUUID()),
        focus: from,
      })),
    );
  }
  const resize = (id: string, ratio: number) => {
    if (projectId)
      run(
        updateLayout(projectId, worktree, (old) => ({
          ...old,
          root: resizeSplit(old.root, id, ratio),
        })),
      );
  };

  async function closeSession(session: LocalSession, confirmed: boolean) {
    await ade.closeSession(session.id, confirmed);
    setMaximize(null);
    await updateLayout(session.projectId, session.worktreePath, (old) =>
      removeTerminalSessions(old, new Set([session.id])),
    );
    await refresh();
  }

  function closeTab(id: string) {
    const tab = tabs.find((item) => item.id === id);
    if (!tab || !projectId) return;
    const ids = new Set(panes(tab.root).map((pane) => pane.sessionId));
    const members = sessions.filter((session) => ids.has(session.id));
    if (members.length === 1 && members[0]) {
      requestClose(members[0]);
      return;
    }
    const live = members.some(isLive);
    const close = async () => {
      const results = await Promise.allSettled(
        members.map((session) => ade.closeSession(session.id, live)),
      );
      const closed = new Set(
        members
          .filter((_, index) => results[index]?.status === "fulfilled")
          .map((session) => session.id),
      );
      if (id === activeTab) setMaximize(null);
      await updateLayout(projectId, worktree, (old) => removeTerminalSessions(old, closed));
      await refresh();
      const failure = results.find((result) => result.status === "rejected");
      if (failure?.status === "rejected") throw failure.reason;
    };
    if (live)
      setOverlay({
        type: "confirm",
        title: "Close terminal tab",
        label: "Stop and close",
        description:
          "Orbit will stop the running terminals in this tab and remove their saved history.",
        focusSubmit: true,
        run: close,
      });
    else run(close());
  }
  function requestClose(session: LocalSession) {
    if (isLive(session))
      setOverlay({
        type: "confirm",
        title: "Close " + session.title,
        description: "Orbit will stop the running terminal and remove its saved history.",
        label: "Stop and close",
        focusSubmit: true,
        run: () => closeSession(session, true),
      });
    else run(closeSession(session, false));
  }
  const restart = (session: LocalSession) =>
    run(ade.restart(session.id).then((value) => refresh().then(() => showSession(value))));
  const renameSession = (session: LocalSession, title: string) =>
    ade.patchSession(session.id, { title }).then(() => refresh());
  async function closeExited() {
    const closed = sessions.filter((session) => !isLive(session));
    await ade.closeExited();
    const groups = new Map(
      closed.map((item) => [workspaceKey(item.projectId, item.worktreePath), item]),
    );
    for (const [key, item] of groups) {
      const removed = new Set(
        closed
          .filter((item) => workspaceKey(item.projectId, item.worktreePath) === key)
          .map((item) => item.id),
      );
      // Closed sessions from removed checkouts have no usable renderer layout.
      if (model.layouts[key])
        await updateLayout(item.projectId, item.worktreePath, (old) =>
          removeTerminalSessions(old, removed),
        );
    }
    setMaximize(null);
    await refresh();
  }
  function editCommand(id?: string) {
    const command = state?.commands.find((value) => value.id === id);
    setOverlay({ type: "quick", ...(command ? { command } : {}) });
  }
  async function runCommand(command: QuickCommand, split: boolean) {
    const scoped = command.projectId
      ? projects.find((item) => item.id === command.projectId && !item.archived)
      : project;
    if (!scoped) throw new Error("Select the command’s project first");
    if (!split) {
      if (!focusedSession || focusedSession.projectId !== scoped.id || !isLive(focusedSession))
        throw new Error("Focus a live terminal in this project first");
      if (!transport?.input(focusedSession.id, command.command + "\r"))
        throw new Error("The focused terminal is disconnected");
      view(focusedSession, "focus");
      return;
    }
    await launch({
      project: scoped,
      path: scoped.id === projectId ? worktree : null,
      preset: "custom",
      title: command.label,
      command: command.command,
      direction: "horizontal",
    });
  }

  function openFile(session: LocalSession, file: string) {
    select(session.projectId, session.worktreePath);
    setDiff({ file, staged: false });
    run(savePreferences({ gitOpen: true }));
  }

  const actions: Record<ShortcutAction, () => void> = {
    palette: () => setPalette((old) => (old === null ? "" : null)),
    newSession: () => launchPreset("shell"),
    search: () => {
      if (focusedSession) view(focusedSession, "search");
    },
    splitRight: () => splitShell(layout.focus, "horizontal"),
    splitDown: () => splitShell(layout.focus, "vertical"),
    nextPane: () => focusAdjacent(1),
    previousPane: () => focusAdjacent(-1),
    maximize: () => {
      if (layout.focus) setMaximize(maximizedPane === layout.focus ? null : layout.focus);
    },
    closePane: () => {
      if (layout.focus) closePane(layout.focus);
    },
    nextTab: () => moveTabFocus(1),
    previousTab: () => moveTabFocus(-1),
    recentTab: () => moveTabFocus(-1, true),
    renameTab: () => setTabToRename(activeTab),
    workspaceBack: () => navigateWorkspace(back),
    workspaceForward: () => navigateWorkspace(forward),
    sidebar: toggleSidebar,
    git: toggleGit,
    settings: () => {
      if (!settings) openSettings();
    },
  };

  useLayoutEffect(() => {
    const zoom = (step: ZoomStep, target: EventTarget | null) => {
      const element = target instanceof Element ? target : null;
      const pane = element?.closest<HTMLElement>("[data-pane-id]");
      const paneId =
        pane?.dataset.paneId ??
        (element?.closest('.terminal-tab[data-current="true"]') ? layout.focus : null);
      if (paneId) {
        setPaneFontSizes((current) => {
          if (step === 0) {
            const updated = { ...current };
            delete updated[paneId];
            return updated;
          }
          const size = Math.max(8, Math.min(36, (current[paneId] ?? preferences.fontSize) + step));
          return { ...current, [paneId]: size };
        });
        return;
      }
      const adjust = (current: number) =>
        step === 0 ? 1 : Math.max(0.5, Math.min(2.5, current + step * 0.1));
      const desktop = window.orbitDesktop;
      if (desktop?.setZoomFactor && desktop.getZoomFactor) {
        const factor = adjust(desktop.getZoomFactor());
        desktop.setZoomFactor(factor);
        setDesktopZoom(factor);
      } else {
        setPageZoom(adjust);
      }
    };
    const unsubscribeZoomShortcut = window.orbitDesktop?.onZoomShortcut?.((step) =>
      zoom(step, document.activeElement),
    );
    const unsubscribeOpenSettings = window.orbitDesktop?.onOpenSettings?.(() => {
      if (!overlay && !settings) {
        setPalette(null);
        openSettings();
      }
    });
    const handle = (event: KeyboardEvent) => {
      if (
        !event.defaultPrevented &&
        !event.isComposing &&
        !event.altKey &&
        (isMac() ? event.metaKey && !event.ctrlKey : event.ctrlKey && !event.metaKey)
      ) {
        const step =
          event.key === "+" || event.key === "="
            ? 1
            : event.key === "-"
              ? -1
              : event.key === "0"
                ? 0
                : null;
        if (step !== null) {
          event.preventDefault();
          event.stopPropagation();
          zoom(step, event.target);
          return;
        }
      }
      if (
        event.defaultPrevented ||
        event.repeat ||
        event.isComposing ||
        overlay ||
        (event.target instanceof HTMLElement &&
          event.target.matches("[data-shortcut], [data-title-editor]"))
      )
        return;
      if (event.target instanceof HTMLElement && event.target.closest('[role="menu"]')) return;
      if (event.key === "Escape" && palette === null) {
        if (mobileSidebar) {
          event.preventDefault();
          setMobileSidebar(false);
          return;
        }
        if (settings) {
          event.preventDefault();
          go(settingsReturn);
          return;
        }
      }
      const editingText =
        event.target instanceof HTMLElement &&
        (event.target.matches("input, textarea, select") || event.target.isContentEditable);
      if (
        event.key === "/" &&
        !event.ctrlKey &&
        !event.metaKey &&
        !event.altKey &&
        !editingText &&
        palette === null
      ) {
        event.preventDefault();
        if (settings) {
          if (narrow) setMobileSidebar(true);
          else if (preferences.sidebarCollapsed) run(savePreferences({ sidebarCollapsed: false }));
          requestAnimationFrame(() =>
            document.querySelector<HTMLInputElement>("[data-sidebar-search]")?.focus(),
          );
        } else {
          setPalette("");
        }
        return;
      }

      const action = shortcutAction(event, preferences.shortcuts);
      const historyAction = action === "workspaceBack" || action === "workspaceForward";
      if (
        !action ||
        (settings && action !== "palette" && action !== "settings" && !historyAction) ||
        (palette !== null && action !== "palette")
      )
        return;
      if (
        [
          "search",
          "renameTab",
          "splitRight",
          "splitDown",
          "closePane",
          "maximize",
          "nextPane",
          "previousPane",
        ].includes(action) &&
        (!focusedSession || control || projectsView || tasksView)
      )
        return;
      if (["nextTab", "previousTab", "recentTab"].includes(action) && tabs.length < 2) return;
      if (
        (control || projectsView || tasksView) &&
        action !== "palette" &&
        action !== "settings" &&
        !historyAction
      )
        return;
      event.preventDefault();
      event.stopPropagation();
      actions[action]();
    };
    window.addEventListener("keydown", handle, true);
    return () => {
      window.removeEventListener("keydown", handle, true);
      unsubscribeZoomShortcut?.();
      unsubscribeOpenSettings?.();
    };
  });
  const keys = (action: ShortcutAction) =>
    shortcutLabel(effectiveShortcut(action, preferences.shortcuts));

  const menus = workspaceMenus({
    projects,
    sessions,
    repositories: git.registry,
    refresh,
    refreshGit: git.refresh,
    select,
    run,
    showSession,
    launch,
    launchIn: (project, path) => run(launch({ project, path, preset: "shell" })),
    restart,
    requestResume,
    requestClose,
    onOpenTask: (taskId) => {
      setFocusedTaskId(taskId);
      go("/tasks");
    },
    setOverlay,
  });

  const headerBrand = narrow ? (
    <IconButton label="Show workspace sidebar" onClick={toggleSidebar}>
      <WorkspaceIcon name="panel" />
    </IconButton>
  ) : preferences.sidebarCollapsed ? (
    <div className="collapsed-brand">
      <strong>Orbit</strong>
      <IconButton label="Show workspace sidebar" onClick={toggleSidebar}>
        <WorkspaceIcon name="panel" />
      </IconButton>
    </div>
  ) : null;
  return (
    <div
      className="orbit-app"
      style={
        {
          "--sidebar-width": preferences.sidebarWidth + "px",
          "--mac-traffic-light-inset": `${Math.round(92 / desktopZoom)}px`,
          "--mac-bar-min-height": `${Math.round(38 / desktopZoom)}px`,
        } as CSSProperties
      }
      data-sidebar-collapsed={preferences.sidebarCollapsed}
      data-mobile-sidebar={mobileSidebar}
      data-mac-titlebar={macTitlebar}
      data-fullscreen={desktopFullscreen}
    >
      <WorkspaceSidebar
        surface={activeSurface}
        settings={settings}
        onToggle={toggleSidebar}
        back={{
          enabled: back !== null,
          run: actions.workspaceBack,
          shortcut: keys("workspaceBack"),
        }}
        forward={{
          enabled: forward !== null,
          run: actions.workspaceForward,
          shortcut: keys("workspaceForward"),
        }}
        onPalette={() => {
          setMobileSidebar(false);
          setPalette("");
        }}
        onSurface={(next) =>
          go(
            next === "control"
              ? "/control"
              : next === "projects"
                ? "/projects"
                : next === "tasks"
                  ? "/tasks"
                  : "/",
          )
        }
      >
        {settings ? (
          <SettingsNavigation
            section={settingsSection}
            onSection={(section) => {
              setSettingsSection(section);
              setMobileSidebar(false);
            }}
            onBack={() => go(settingsReturn)}
          />
        ) : (
          <Sidebar
            projects={projects}
            sessions={sessions}
            git={git.registry}
            activeProject={projectId}
            activeSession={focusedSession?.id ?? null}
            activeWorktree={worktree}
            busy={!state && !error}
            onProject={(id) => select(id, null)}
            onSession={(item) => run(showSession(item))}
            onWorktree={(item, tree) => select(item.id, tree.path)}
            onAdd={() => setOverlay({ type: "project" })}
            onSettings={openSettings}
            onNew={(item) => run(launch({ project: item, path: null, preset: "shell" }))}
            gitOpen={preferences.gitOpen}
            onGit={() => {
              setMobileSidebar(false);
              if (control) {
                go("/");
                if (!preferences.gitOpen) run(savePreferences({ gitOpen: true }));
              } else toggleGit();
            }}
            onCommands={() => {
              setMobileSidebar(false);
              if (control) go("/");
              if (commands.length === 1 && commands[0])
                setOverlay({ type: "run", command: commands[0] });
              else setPalette("quick commands");
            }}
            onCloseExited={() => run(closeExited())}
            onRenameSession={renameSession}
            onError={report}
            projectMenu={menus.projectMenu}
            worktreeMenu={menus.worktreeMenu}
            sessionMenu={menus.sessionMenu}
          />
        )}
      </WorkspaceSidebar>
      {!preferences.sidebarCollapsed && !narrow && (
        <ResizeHandle
          axis="x"
          value={preferences.sidebarWidth}
          min={220}
          max={520}
          step={12}
          label="Resize projects sidebar"
          onPreview={(value, element) =>
            element.parentElement?.style.setProperty("--sidebar-width", value + "px")
          }
          onCommit={(value) => run(savePreferences({ sidebarWidth: Math.round(value) }))}
          onReset={() => run(savePreferences({ sidebarWidth: 288 }))}
        />
      )}
      {narrow && mobileSidebar && (
        <button
          className="sidebar-scrim"
          aria-label="Hide projects sidebar"
          onClick={() => setMobileSidebar(false)}
        />
      )}
      <div className="workspace-surface" inert={narrow && mobileSidebar}>
        {(notice || error) && (
          <div className="app-alert" role="alert">
            <span>{notice || error}</span>
            {error && (
              <Button variant="ghost" size="sm" onClick={() => run(refresh())}>
                Retry
              </Button>
            )}
            {notice && (
              <IconButton label="Dismiss notification" onClick={() => setNotice("")}>
                <X />
              </IconButton>
            )}
          </div>
        )}
        <div className="screen-frame">
          <div className="ade-frame" inert={overlayPage} data-background={overlayPage}>
            <main className="workspace-main">
              <div className="workspace-body">
                <div className="editor-area">
                  <div className="terminal-top">
                    {headerBrand}
                    {project && (
                      <TerminalTabs
                        tabs={tabs}
                        active={activeTab}
                        editing={tabToRename}
                        onEdit={setTabToRename}
                        renameShortcut={keys("renameTab")}
                        sessions={sessions}
                        shortcut={keys("newSession")}
                        onNew={() => launchPreset("shell")}
                        onSelect={switchTab}
                        onClose={closeTab}
                        onDrop={(id, target, after) =>
                          run(
                            updateLayout(project.id, worktree, (old) =>
                              reorderTerminalTab(old, id, target, after),
                            ),
                          )
                        }
                        onRename={(id, title) =>
                          run(
                            updateLayout(project.id, worktree, (old) =>
                              renameTerminalTab(old, id, title),
                            ),
                          )
                        }
                        onDropPane={dropPaneOnTab}
                        onLaunch={launchPreset}
                      />
                    )}
                    {narrow && layoutPanes.length > 1 && (
                      <button
                        type="button"
                        className="mobile-pane-switch"
                        aria-label="Focus next pane"
                        onClick={() => focusAdjacent(1)}
                      >
                        <SplitSquareHorizontal />
                        {layoutPanes.findIndex((pane) => pane.paneId === layout.focus) + 1}/
                        {layoutPanes.length}
                      </button>
                    )}
                  </div>
                  {focusedSession &&
                    (focusedSession.nextAction ||
                      focusedSession.notes ||
                      focusedSession.linkedTaskId) && (
                      <div className="terminal-context">
                        <div>
                          <strong>
                            {focusedSession.nextAction ||
                              (focusedSession.linkedTaskId
                                ? "Task " + focusedSession.linkedTaskId
                                : focusedSession.title)}
                          </strong>
                          {focusedSession.notes && <p>{focusedSession.notes}</p>}
                        </div>
                        <button
                          type="button"
                          onClick={() => setOverlay({ type: "session", session: focusedSession })}
                        >
                          Session details
                        </button>
                      </div>
                    )}
                  {layout.root && transport && project ? (
                    <Suspense
                      fallback={
                        <div className="editor-loading" role="status">
                          Loading terminals…
                        </div>
                      }
                    >
                      <div className="terminal-deck">
                        {tabs
                          .filter((tab) => tab.id === activeTab || tab.id === warmTab)
                          .map((tab) => {
                            const visible = tab.id === activeTab;
                            return (
                              <div
                                className="terminal-tab-panel"
                                key={scope + "/" + tab.id}
                                data-tab-panel={tab.id}
                                hidden={!visible}
                                inert={!visible}
                              >
                                <SplitWorkspace
                                  layout={tab}
                                  maximized={visible ? maximizedPane : null}
                                  sessions={sessions}
                                  connection={connection}
                                  transport={transport}
                                  appearance={preferences}
                                  paneFontSizes={paneFontSizes}
                                  // Concurrent WebGL panes share xterm's font atlas. Use the
                                  // independent DOM renderer for nested layouts and hidden tabs.
                                  allowWebgl={visible && tab.root?.type === "leaf"}
                                  theme={theme}
                                  request={visible ? viewRequest : null}
                                  keys={keys}
                                  onFocus={focus}
                                  onSplit={splitShell}
                                  onEqualize={() =>
                                    run(
                                      updateLayout(project.id, worktree, (old) => ({
                                        ...old,
                                        root: equalizeSplits(old.root),
                                      })),
                                    )
                                  }
                                  onRename={renameSession}
                                  onResize={resize}
                                  onDrop={dropPane}
                                  onMaximize={(id) => {
                                    focus(id);
                                    setMaximize((old) => (old === id ? null : id));
                                  }}
                                  onClose={closePane}
                                  onRestart={restart}
                                  onView={view}
                                  onDetails={(session) => setOverlay({ type: "session", session })}
                                  onError={report}
                                  onFile={openFile}
                                />
                              </div>
                            );
                          })}
                      </div>
                    </Suspense>
                  ) : (
                    <div className="workspace-empty">
                      <div className="empty-content">
                        <div className="empty-mark">
                          <img src={orbitLogoUrl} alt="" />
                        </div>
                        <h1>
                          {project
                            ? "Open a terminal"
                            : !state && !error
                              ? "Connecting to Orbit"
                              : "Start with a project"}
                        </h1>
                        <p>
                          {project
                            ? "Launch a shell or an agent in this workspace."
                            : "Add a local folder to open terminals and manage Git worktrees."}
                        </p>
                        <div className="empty-actions">
                          <Button
                            className="primary"
                            onClick={() =>
                              project ? launchPreset("shell") : setOverlay({ type: "project" })
                            }
                          >
                            <WorkspaceIcon name={project ? "terminal" : "plus"} />
                            {project ? "Open shell" : "Add project"}
                          </Button>
                        </div>
                      </div>
                    </div>
                  )}
                </div>
                {preferences.gitOpen && (
                  <GitDrawer
                    project={project}
                    data={git.data}
                    path={worktree}
                    error={git.error}
                    selection={diff}
                    onSelect={setDiff}
                    onRefresh={git.refresh}
                    onCreate={() => {
                      if (project) setOverlay({ type: "worktree", project });
                    }}
                    onClose={toggleGit}
                  />
                )}
              </div>
              <footer className="status-bar">
                <span className="status-project" title={git.data?.branch ?? project?.name}>
                  <WorkspaceIcon name="git" />{" "}
                  {git.data?.branch ?? focusedSession?.branch ?? project?.name ?? "Workspace"}
                </span>
                <span className="status-spacer" />
                <span>
                  <StatusDot status={error ? "offline" : connection} />
                  {error
                    ? "Runtime offline"
                    : connection === "online"
                      ? "Local runtime"
                      : "Connecting"}
                </span>
                <span>{state?.activePtys ?? 0} active</span>
              </footer>
            </main>
          </div>
          {settings && (
            <Settings
              section={settingsSection}
              key={settingsSection}
              leading={headerBrand}
              state={state}
              preferences={preferences}
              save={savePreferences}
              refresh={refresh}
              editCommand={editCommand}
              deleteCommand={(id) =>
                setOverlay({
                  type: "confirm",
                  title: "Delete quick command",
                  label: "Delete command",
                  description: "Remove this saved command from Orbit?",
                  run: async () => {
                    await ade.deleteCommand(id);
                    await refresh();
                  },
                })
              }
              clearSnapshots={() =>
                setOverlay({
                  type: "confirm",
                  title: "Clear exited snapshots",
                  label: "Clear snapshots",
                  description:
                    "Delete saved scrollback for exited terminals. Their session records stay in Orbit.",
                  run: async () => {
                    await ade.clearSnapshots();
                    await refresh();
                  },
                })
              }
            />
          )}
          {control && (
            <main className="control-view">
              <header className="control-heading">
                {headerBrand}
                <h1>Control Center</h1>
              </header>
              <section className="control-empty">
                <LayoutDashboard />
                <p>Shared projects, tasks, and readiness will be available here in Phase 02.</p>
                <Button variant="outline" onClick={() => go("/")}>
                  <WorkspaceIcon name="terminal" /> Back to Terminal
                </Button>
              </section>
            </main>
          )}
          {projectsView && (
            <main className="control-view">
              <header className="control-heading">
                {headerBrand}
                <h1>Projects</h1>
              </header>
              <section className="control-empty">
                <FolderGit2 />
                <p>Project portfolio overview and readiness tracking will live here (Phase 02).</p>
                <Button variant="outline" onClick={() => go("/")}>
                  <WorkspaceIcon name="terminal" /> Back to Terminal
                </Button>
              </section>
            </main>
          )}
          {tasksView && (
            <TasksView
              leading={headerBrand}
              projects={projects}
              sessions={sessions}
              activeProjectId={projectId}
              initialTaskId={focusedTaskId}
              onOpenSession={showSession}
              onRefreshWorkspace={refresh}
              onReport={report}
            />
          )}
        </div>
      </div>
      {palette !== null && (
        <CommandPalette
          initialQuery={palette}
          items={workspacePalette({
            projects,
            sessions,
            repositories: git.registry,
            commands,
            hasTerminal: Boolean(focusedSession),
            canBack: back !== null,
            canForward: forward !== null,
            requestResume,
            select,
            setOverlay,
            keys,
            actions,
            theme,
            openSettings,
            showSession: (session) => run(showSession(session)),
            toggleTheme: () => run(savePreferences({ theme: theme === "dark" ? "light" : "dark" })),
            launchPreset: (preset) => {
              if (overlayPage) go("/");
              launchPreset(preset);
            },
          })}
          onClose={() => setPalette(null)}
        />
      )}
      {overlay && (
        <WorkspaceDialog
          overlay={overlay}
          handlers={{
            state,
            ...(project ? { activeProject: project } : {}),
            onClose: () => setOverlay(null),
            onLaunch: launch,
            onProject: async (name, path, previous, appearance) => {
              if (previous)
                await ade.patchProject(previous.id, {
                  name,
                  ...(appearance ? { appearance } : {}),
                });
              else {
                const value = await ade.addProject({ name, repoPath: path });
                select(value.id, null);
              }
              await refresh();
            },
            onWorktree: async (item, name, base) => {
              const tree = await ade.createWorktree(item.id, name, base);
              select(item.id, tree.path);
              git.refresh();
            },
            onSession: (item, data) =>
              ade
                .patchSession(item.id, {
                  title: formText(data, "title"),
                  linkedTaskId: formText(data, "task") || null,
                  nextAction: formText(data, "next"),
                  notes: formText(data, "notes"),
                })
                .then(() => refresh()),
            onQuick: (label, command, scope, id) =>
              ade.saveCommand(id, { label, command, projectId: scope }).then(() => refresh()),
            onRun: runCommand,
          }}
        />
      )}
    </div>
  );
}
