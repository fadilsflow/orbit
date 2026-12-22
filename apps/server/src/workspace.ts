import { randomUUID } from "node:crypto";
import { promptHookCommand } from "./managed-prompt-hook.ts";
import { basename, join } from "node:path";
import type {
  CreateWorktree,
  GitFileTarget,
  Layout,
  Preferences,
  ProjectPatch,
  QuickCommandInput,
  SessionPatch,
  WorktreeRemoval,
} from "@orbit/contracts/ade";
import { presetLabels, shortcutDefaults, type ProjectAppearance } from "@orbit/contracts/ade";
import type {
  CreateProjectRequest,
  CreateTerminalSessionRequest,
  SplitLayoutNode,
  TerminalPreset,
} from "@orbit/contracts/domain";
import { isAgentPreset, isTaskAgentSession } from "@orbit/contracts/tasks";
import { clampRatio, composeTabs, panes, terminalTabs } from "@orbit/contracts/layout";
import { validChord } from "@orbit/contracts/shortcuts";
import { AdeFailure, fail } from "./failure.ts";
import {
  canonicalDirectory,
  checkoutBranch,
  createWorktree,
  gitDiff,
  gitStatus,
  projectDirectory,
  removeWorktree,
  scopedTerminalDirectory,
  stageFile,
} from "./git.ts";
import {
  findExecutable,
  launchConfig,
  providerCapabilities,
  verifyOpencodeSessionExists,
} from "./processes.ts";
import type { LocalStore } from "./storage.ts";
import type { TerminalManager } from "./terminals.ts";

const title = (input: string, fallback?: string) => {
  const value = input.trim() || fallback || "";
  if (!value || value.length > 100) fail("Enter a name between 1 and 100 characters");
  return value;
};
const numeric = (value: number, min: number, max: number) =>
  Number.isFinite(value) && value >= min && value <= max;

function validatePreferences(value: Preferences) {
  if (
    !numeric(value.sidebarWidth, 220, 520) ||
    !numeric(value.fontSize, 9, 28) ||
    !numeric(value.lineHeight, 1, 2) ||
    !numeric(value.scrollback, 100, 10000) ||
    !Number.isInteger(value.scrollback) ||
    !value.fontFamily.trim() ||
    value.fontFamily.length > 180
  ) {
    fail("One or more appearance settings are outside the supported range");
  }
  for (const config of Object.values(value.presets)) {
    if (
      config.executable.length > 1024 ||
      config.executable.includes("\0") ||
      config.args.length > 32 ||
      config.args.some((arg) => arg.length > 2048 || arg.includes("\0"))
    )
      fail("Invalid executable or arguments");
  }
  const shortcuts = Object.entries(value.shortcuts);
  if (
    shortcuts.length !== Object.keys(shortcutDefaults).length ||
    new Set(shortcuts.map(([, binding]) => binding).filter(Boolean)).size !==
      shortcuts.filter(([, binding]) => binding).length ||
    shortcuts.some(
      ([action, binding]) => !Object.hasOwn(shortcutDefaults, action) || !validChord(binding),
    )
  ) {
    fail("Shortcut bindings must be valid and unique");
  }
}

export function createWorkspace(store: LocalStore, terminals: TerminalManager, directory: string) {
  const validateAppearance = (appearance: ProjectAppearance) => {
    const value = appearance.value.normalize("NFC").trim();
    switch (appearance.kind) {
      case "icon":
        return appearance;
      case "emoji":
        if (
          value.length > 32 ||
          !/\p{Extended_Pictographic}|\p{Regional_Indicator}|\u20e3/u.test(value) ||
          [...new Intl.Segmenter().segment(value)].length !== 1
        )
          fail("Enter one emoji");
        return { kind: appearance.kind, value };
      case "letters":
        if (!/^[\p{L}\p{N}]{1,3}$/u.test(value)) fail("Enter one to three letters or digits");
        return { kind: appearance.kind, value };
      case "github":
        if (!/^[a-z0-9](?:[a-z0-9-]{0,37}[a-z0-9])?$/i.test(value)) fail("Enter a GitHub username");
        return { kind: appearance.kind, value };
    }
  };
  const project = (id: string) => store.getProject(id) ?? fail("Project not found", 404);
  const session = (id: string) => store.getSession(id) ?? fail("Terminal session not found", 404);
  const activeProject = (id: string) => {
    const value = project(id);
    if (value.archived) fail("Restore the archived project first", 409);
    return value;
  };

  const visibleSessions = (id?: string) =>
    store.listSessions(id).map((item) => {
      const detectedAgent = terminals.agent(item.id);
      return detectedAgent
        ? { ...item, detectedAgent, agentActivity: terminals.activity(item.id) }
        : item;
    });
  const layoutScope = async (id: string, path?: string | null) => {
    const target = project(id);
    if (path == null) return null;
    const checkout = await projectDirectory(target, path);
    return checkout === target.repoPath ? null : checkout;
  };

  return {
    state: () => ({
      projects: store.listProjects(),
      sessions: visibleSessions(),
      commands: store.listCommands(),
      preferences: store.getPreferences(),
      dbPath: store.dbPath,
      activePtys: terminals.count(),
      snapshotCount: store.snapshotCount(),
      promptHookCommand,
    }),
    projects: () => ({ projects: store.listProjects() }),
    sessions: (id?: string) => {
      if (id) project(id);
      return visibleSessions(id);
    },
    createProject: async (input: CreateProjectRequest) => {
      const repoPath = await canonicalDirectory(input.repoPath.trim());
      if (store.listProjects().some((item) => item.repoPath === repoPath))
        fail("This folder is already registered", 409);
      const value = {
        id: randomUUID(),
        name: title(input.name, basename(repoPath) || repoPath),
        repoPath,
        pinned: false,
        archived: false,
        position: Date.now(),
        createdAt: new Date().toISOString(),
      };
      store.upsertProject(value);
      return value;
    },
    patchProject: (id: string, patch: typeof ProjectPatch.Type) => {
      const old = project(id);
      if (patch.position !== undefined && !Number.isFinite(patch.position))
        fail("Invalid project position");
      const value = {
        ...old,
        name: patch.name === undefined ? old.name : title(patch.name),
        pinned: patch.pinned ?? old.pinned,
        archived: patch.archived ?? old.archived,
        position: patch.position ?? old.position,
        ...(patch.appearance ? { appearance: validateAppearance(patch.appearance) } : {}),
      };
      store.upsertProject(value);
      return value;
    },
    deleteProject: async (id: string, confirmed: boolean) => {
      project(id);
      if (!confirmed) fail("Confirm project removal first", 409);
      await Promise.all(store.listSessions(id).map((item) => terminals.stop(item.id)));
      store.deleteProject(id);
    },
    createSession: async (input: CreateTerminalSessionRequest) => {
      const target = activeProject(input.projectId);
      const checkout = await projectDirectory(target, input.worktreePath);
      const worktreePath = checkout === target.repoPath ? null : checkout;
      let cwd = checkout;
      if (input.inheritFromSessionId) {
        const source = session(input.inheritFromSessionId);
        if (source.projectId !== target.id || source.worktreePath !== worktreePath) {
          fail("Source terminal is outside the registered checkout", 403);
        }
        const candidate = (await terminals.directory(source.id)) ?? source.cwd;
        try {
          cwd = await scopedTerminalDirectory(checkout, candidate);
        } catch (cause) {
          if (!(cause instanceof AdeFailure) || ![403, 404].includes(cause.status)) throw cause;
          // A shell can cd outside its checkout, but Orbit can only launch inside it.
        }
      }
      if (input.command && (input.command.length > 8192 || input.command.includes("\0")))
        fail("Invalid custom command");
      if (
        input.preset === "custom" &&
        !input.command?.trim() &&
        !store.getPreferences().presets.custom.executable.trim()
      ) {
        fail("Enter a command or configure a custom executable in Settings");
      }
      if (input.resume) {
        const id = input.resume.id;
        const validId =
          id !== null &&
          (input.preset === "opencode"
            ? /^[a-zA-Z0-9_-]{8,128}$/.test(id)
            : /^[a-f0-9]{8}(?:-[a-f0-9]{4}){3}-[a-f0-9]{12}$/i.test(id));
        if (
          !isAgentPreset(input.preset) ||
          (id === null ? input.preset !== "codex" && input.preset !== "claude" : !validId)
        )
          fail("Enter a valid conversation ID for this provider");
      }
      if (input.initialPrompt && input.initialPrompt.length > 32000)
        fail("Initial prompt exceeds 32,000 characters");
      const branch = await checkoutBranch(checkout);
      const now = new Date().toISOString();
      const assignedSessionId =
        input.preset === "claude" && !input.resume?.id
          ? (input.nativeSessionId ?? randomUUID())
          : (input.nativeSessionId ?? null);
      const nativeSessionId = input.resume?.id ?? assignedSessionId ?? null;
      const nativeSessionSource = input.resume?.id
        ? ("manual" as const)
        : assignedSessionId
          ? ("assigned" as const)
          : null;
      const value = {
        id: randomUUID(),
        projectId: target.id,
        title: title(input.title ?? "", presetLabels[input.preset]),
        titleMode: input.title?.trim() ? ("manual" as const) : ("default" as const),
        preset: input.preset,
        command: input.command ?? null,
        cwd,
        worktreePath,
        branch,
        status: "idle" as const,
        exitCode: null,
        linkedTaskId: input.linkedTaskId ?? null,
        createdAt: now,
        updatedAt: now,
        lastUsedAt: now,
        isAgentSession: isAgentPreset(input.preset),
        archived: false,
        nativeSessionId,
        nativeSessionSource,
        pinned: false,
        position: Date.now(),
        notes: "",
        nextAction: "",
        error: null,
        revision: 0,
        ...(input.resume ? { resume: input.resume } : {}),
      };
      store.upsertSession(value);
      return (
        (await terminals.spawn(value, input.cols, input.rows, {
          initialPrompt: input.initialPrompt,
          assignedSessionId:
            input.preset === "claude" && !input.resume?.id && assignedSessionId
              ? assignedSessionId
              : undefined,
        })) ?? session(value.id)
      );
    },
    patchSession: (id: string, patch: typeof SessionPatch.Type) => {
      const old = session(id);
      if (
        (patch.notes?.length ?? 0) > 10000 ||
        (patch.nextAction?.length ?? 0) > 1000 ||
        (patch.linkedTaskId?.length ?? 0) > 100 ||
        (patch.position !== undefined && !Number.isFinite(patch.position))
      )
        fail("Session details exceed their limits");
      if (patch.nativeSessionId && !/^[a-zA-Z0-9_-]{8,128}$/.test(patch.nativeSessionId))
        fail("Enter a valid native session ID");
      if (patch.archived === true && terminals.busy(id))
        fail("Stop the session before archiving", 409);
      const value = {
        ...old,
        title: patch.title === undefined ? old.title : title(patch.title),
        ...(patch.title === undefined ? {} : { titleMode: "manual" as const }),
        pinned: patch.pinned ?? old.pinned,
        position: patch.position ?? old.position,
        notes: patch.notes ?? old.notes,
        nextAction: patch.nextAction ?? old.nextAction,
        linkedTaskId: patch.linkedTaskId === undefined ? old.linkedTaskId : patch.linkedTaskId,
        archived: patch.archived ?? old.archived,
        ...(patch.lastUsedAt !== undefined ? { lastUsedAt: patch.lastUsedAt } : {}),
        ...(patch.nativeSessionId !== undefined
          ? {
              nativeSessionId: patch.nativeSessionId,
              nativeSessionSource: patch.nativeSessionId ? ("manual" as const) : null,
            }
          : {}),
      };
      store.upsertSession(value);
      if (value.archived && !old.archived) store.detachSession(value);
      return value;
    },
    openSession: (id: string) => {
      const old = session(id);
      const now = new Date().toISOString();
      const value = { ...old, lastUsedAt: now };
      store.upsertSession(value);
      return value;
    },
    stopSession: async (id: string) => {
      session(id);
      await terminals.stop(id);
      return session(id);
    },
    archiveSession: (id: string, archived: boolean) => {
      const old = session(id);
      if (archived && terminals.busy(id)) fail("Stop the session before archiving", 409);
      const value = { ...old, archived, updatedAt: new Date().toISOString() };
      store.upsertSession(value);
      if (archived) store.detachSession(value);
      return value;
    },
    resumeSession: async (
      id: string,
      options: { readonly allowConcurrent?: boolean; readonly nativeSessionId?: string | null },
    ) => {
      const old = session(id);
      if (terminals.busy(id)) {
        const now = new Date().toISOString();
        const touched = { ...old, lastUsedAt: now };
        store.upsertSession(touched);
        return touched;
      }
      const target = activeProject(old.projectId);
      const checkout = await projectDirectory(target, old.worktreePath);
      await scopedTerminalDirectory(checkout, old.cwd);
      const effectivePreset = isAgentPreset(old.preset)
        ? old.preset
        : (terminals.agent(id) ?? null);
      if (!effectivePreset || !isTaskAgentSession(old))
        return fail("Only Agent Sessions support native resume", 400);
      const candidateId = (
        options.nativeSessionId ??
        old.nativeSessionId ??
        old.resume?.id ??
        ""
      ).trim();
      if (!candidateId) {
        return fail(
          "No native session ID is recorded for this session. Provide a valid session ID to resume, or start a new session.",
          409,
        );
      }
      if (
        effectivePreset === "opencode"
          ? !/^[a-zA-Z0-9_-]{8,128}$/.test(candidateId)
          : !/^[a-f0-9]{8}(?:-[a-f0-9]{4}){3}-[a-f0-9]{12}$/i.test(candidateId)
      ) {
        return fail(
          "The recorded native session ID is not valid for " + presetLabels[effectivePreset],
          400,
        );
      }
      const { executable } = launchConfig(store.getPreferences(), effectivePreset);
      const resolved = await findExecutable(executable);
      if (!resolved) {
        return fail(
          `${presetLabels[effectivePreset]} CLI is not available on PATH (${executable}). Configure it in Settings before resuming.`,
          422,
        );
      }
      if (effectivePreset === "opencode") {
        const status = await verifyOpencodeSessionExists(resolved, old.cwd, candidateId);
        if (status === "missing") {
          fail(
            `OpenCode session "${candidateId}" was not found in this project. Resume aborted to avoid starting a new conversation.`,
            409,
          );
        }
      }
      const concurrent = store
        .listSessions()
        .some(
          (item) =>
            item.id !== old.id &&
            !item.archived &&
            item.cwd === old.cwd &&
            isTaskAgentSession(item) &&
            terminals.busy(item.id),
        );
      if (concurrent && !options.allowConcurrent) {
        fail(
          "Another Agent Session is running in this working directory. Confirm before resuming concurrently.",
          409,
        );
      }
      const branch = await checkoutBranch(checkout);
      const now = new Date().toISOString();
      const value = {
        ...old,
        branch,
        archived: false,
        lastUsedAt: now,
        updatedAt: now,
        nativeSessionId: candidateId,
        nativeSessionSource:
          options.nativeSessionId !== undefined
            ? ("manual" as const)
            : (old.nativeSessionSource ?? "manual"),
        resume: { id: candidateId },
        error: null,
        revision: old.revision + 1,
      };
      store.upsertSession(value);
      return (
        (await terminals.spawn(value, undefined, undefined, {
          presetOverride: effectivePreset,
          resumeOverride: { id: candidateId },
        })) ?? session(id)
      );
    },
    providers: () => providerCapabilities(store.getPreferences()),
    restart: async (id: string) => {
      const old = session(id);
      if (terminals.busy(id)) fail("Session is already running", 409);
      const target = activeProject(old.projectId);
      const checkout = await projectDirectory(target, old.worktreePath);
      await scopedTerminalDirectory(checkout, old.cwd);
      const branch = await checkoutBranch(checkout);
      const value = { ...old, branch, revision: old.revision + 1 };
      store.upsertSession(value);
      return (await terminals.spawn(value)) ?? session(id);
    },
    closeSession: async (id: string, confirmed: boolean) => {
      session(id);
      if (terminals.busy(id) && !confirmed) fail("Confirm before closing a live terminal", 409);
      await terminals.stop(id);
      store.deleteSession(id);
    },
    closeExited: async (id?: string) => {
      if (id) project(id);
      for (const item of store.listSessions(id)) {
        if ((item.status === "exited" || item.status === "error") && !terminals.busy(item.id))
          store.deleteSession(item.id);
      }
    },
    layout: async (id: string, path?: string | null) =>
      store.getLayout(id, await layoutScope(id, path)),
    saveLayout: async (id: string, value: Layout, path?: string | null) => {
      const scope = await layoutScope(id, path);
      const seen = new Set<string>();
      const sessions = new Set<string>();
      function validate(node: SplitLayoutNode, depth: number): SplitLayoutNode {
        const key = node.type === "leaf" ? node.paneId : node.splitId;
        if (depth > 32 || seen.size >= 127 || !key || key.length > 100 || seen.has(key))
          fail("Invalid or oversized split layout");
        seen.add(key);
        if (node.type === "leaf") {
          const item = session(node.sessionId);
          if (item.projectId !== id || item.worktreePath !== scope || sessions.has(node.sessionId))
            fail("Pane session is outside this layout", 403);
          sessions.add(node.sessionId);
          return node;
        }
        return {
          ...node,
          ratio: clampRatio(node.ratio),
          first: validate(node.first, depth + 1),
          second: validate(node.second, depth + 1),
        };
      }
      const tabs = terminalTabs(value);
      const tabIds = new Set(tabs.map((tab) => tab.id));
      if (
        tabs.length > 64 ||
        tabIds.size !== tabs.length ||
        tabs.some(
          (tab) =>
            !tab.id ||
            tab.id.length > 100 ||
            (tab.title !== undefined && (!tab.title.trim() || tab.title.length > 100)),
        ) ||
        (value.tabs &&
          (!value.root ||
            !Number.isInteger(value.tabs.activeIndex) ||
            value.tabs.activeIndex < 0 ||
            value.tabs.activeIndex > value.tabs.parked.length))
      )
        fail("Invalid terminal tabs");
      const validated = tabs.map((tab) => {
        const root = validate(tab.root, 0);
        const leaves = panes(root);
        const focus = leaves.some((pane) => pane.paneId === tab.focus)
          ? tab.focus
          : (leaves[0]?.paneId ?? null);
        return { ...tab, root, focus };
      });
      const layout = composeTabs(validated, value.tabs?.activeId ?? "initial");
      store.setLayout(id, layout, scope);
      return layout;
    },
    git: async (id: string, path?: string) => {
      const result = await gitStatus(project(id), path);
      store.setWorktrees(id, result.worktrees);
      return result;
    },
    diff: async (id: string, input: typeof GitFileTarget.Type) => ({
      text: await gitDiff(project(id), input.path, input.file, input.staged),
    }),
    stage: (id: string, input: typeof GitFileTarget.Type) =>
      stageFile(activeProject(id), input.path, input.file, input.staged),
    createWorktree: (id: string, input: typeof CreateWorktree.Type) =>
      createWorktree(activeProject(id), join(directory, "worktrees"), input.name, input.base),
    removeWorktree: (id: string, input: typeof WorktreeRemoval.Type) => {
      if (
        store
          .listSessions(id)
          .some((item) => item.worktreePath === input.path && terminals.busy(item.id))
      )
        fail("Close live sessions in this worktree first", 409);
      return removeWorktree(activeProject(id), input.path, input.force);
    },
    preferences: (value: Preferences) => {
      validatePreferences(value);
      store.setPreferences(value);
      return value;
    },
    availability: async (preset: TerminalPreset) => {
      const { executable } = launchConfig(store.getPreferences(), preset);
      const resolved = await findExecutable(executable);
      return { available: Boolean(resolved), executable, resolved };
    },
    saveCommand: (id: string | undefined, input: typeof QuickCommandInput.Type) => {
      if (input.projectId) activeProject(input.projectId);
      if (!input.command.trim() || input.command.length > 8192 || input.command.includes("\0"))
        fail("Enter a command between 1 and 8192 characters");
      if (id && !store.listCommands().some((item) => item.id === id))
        fail("Quick command not found", 404);
      const value = { ...input, id: id ?? randomUUID(), label: title(input.label) };
      store.setCommand(value);
      return value;
    },
    deleteCommand: store.deleteCommand,
    clearSnapshots: store.clearExitedSnapshots,
  };
}
