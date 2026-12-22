import { SerializeAddon } from "@xterm/addon-serialize";
import { Unicode11Addon } from "@xterm/addon-unicode11";
import Headless from "@xterm/headless";
import * as NodePty from "node-pty";
import type { IPty } from "node-pty";
import { randomUUID } from "node:crypto";
import { titleFromPrompt } from "./prompt-title.ts";
import type { LocalSession, TerminalHookEvent, TerminalAgent } from "@orbit/contracts/ade";
import type {
  AgentActivity,
  TerminalClientFrame,
  TerminalServerFrame,
} from "@orbit/contracts/domain";
import { programActivity, statusQueryReply } from "./agent-activity.ts";
import { fail } from "./failure.ts";
import {
  findExecutable,
  launchConfig,
  listOpencodeSessionIds,
  stopProcessTree,
  terminalDirectory,
  terminalEnv,
} from "./processes.ts";
import type { LocalStore, Snapshot } from "./storage.ts";
import { basename } from "node:path";
import { readCodexSessions } from "./codex-prompt.ts";
import {
  claudePromptArgs,
  ensureAntigravityPromptHook,
  ensureClaudePromptHook,
} from "./managed-prompt-hook.ts";
import { scopedTerminalDirectory } from "./git.ts";
import { inspectTerminalAgents } from "./terminal-agents.ts";

const FRAME_BYTES = 64 * 1024;
const SNAPSHOT_BYTES = 1024 * 1024;
const HIGH_WATER = 256 * 1024;
const LOW_WATER = 64 * 1024;
const ACK_WINDOW = 8;
const { Terminal } = Headless;
type Send = (frame: TerminalServerFrame) => void;
type Subscription = { sent: number; acked: number; waiting: boolean; send: Send };
type Running = ReturnType<typeof createRunning>;

const boundedSize = (value: number, fallback: number, cap: number) =>
  Number.isSafeInteger(value) && value >= 2 ? Math.min(cap, value) : fallback;

function createRunning(
  pty: IPty,
  initial: Snapshot | undefined,
  cols: number,
  rows: number,
  scrollback: number,
  promptToken: string,
) {
  const screen = new Terminal({ cols, rows, scrollback, allowProposedApi: true });
  const serialize = new SerializeAddon();
  screen.loadAddon(serialize);
  screen.loadAddon(new Unicode11Addon());
  screen.unicode.activeVersion = "11";
  return {
    pty,
    promptToken,
    screen,
    serialize,
    cols,
    rows,
    sequence: initial?.sequence ?? 0,
    truncated: initial?.truncated ?? false,
    received: 0,
    pending: "",
    resize: undefined as { cols: number; rows: number } | undefined,
    writing: false,
    paused: false,
    dirty: false,
    flushTimer: undefined as ReturnType<typeof setTimeout> | undefined,
    lastActivity: Date.now(),
    savedActivity: Date.now(),
    idle: false,
    drain: undefined as (() => void) | undefined,
    stop: undefined as Promise<void> | undefined,
    ended: false,
    hasInput: false,
    agent: undefined as TerminalAgent | undefined,
    observedPid: undefined as number | undefined,
    agentActivity: undefined as
      | { agent: TerminalAgent; value: AgentActivity; source: "hook" | "osc" | "rollout" }
      | undefined,
  };
}

export function createTerminalManager(store: LocalStore, port = 4170, autoHooks = true) {
  const running = new Map<string, Running>();
  const subscriptions = new Map<string, Map<Send, Subscription>>();
  const activitySubscribers = new Set<Send>();
  const starting = new Set<string>();
  let closing = false;
  let inspecting = false;
  let inspectionFailed = false;

  const managedHooks = new Map<"claude" | "antigravity", Promise<boolean>>();
  function preparePromptHook(agent: "claude" | "antigravity") {
    if (!autoHooks) return Promise.resolve(false);
    const previous = managedHooks.get(agent);
    if (previous) return previous;
    const available = agent === "claude" ? "claude" : "agy";
    const prepared = findExecutable(available)
      .then(async (file) => {
        if (!file) return false;
        if (agent === "claude") await ensureClaudePromptHook();
        else await ensureAntigravityPromptHook();
        return true;
      })
      .catch(() => {
        console.warn(
          `Could not configure ${agent} session hooks. Existing hook settings were preserved.`,
        );
        return false;
      });
    managedHooks.set(agent, prepared);
    return prepared;
  }

  function publishActivity(
    id: string,
    live: Running,
    agent: TerminalAgent,
    value: AgentActivity | null,
    source: "hook" | "osc" | "rollout",
  ) {
    const previous = live.agentActivity;
    if (source === "rollout" && previous?.source === "osc") return;
    if (value === null && !previous) return;
    live.agentActivity = value ? { agent, value, source } : undefined;
    if (previous?.agent === agent && previous.value === value) return;
    for (const send of activitySubscribers)
      send({ type: "agent-activity", sessionId: id, agent, activity: value });
  }

  async function refreshAgents() {
    if (inspecting || closing || !running.size) return;
    inspecting = true;
    const active = [...running].filter(([, live]) => !live.ended);
    try {
      const agents = await inspectTerminalAgents(new Set(active.map(([, live]) => live.pty.pid)));
      const codex = new Map<
        number,
        {
          id: string;
          live: Running;
          cwd: string;
          writers: ReadonlyArray<number>;
          wantTitle: boolean;
        }
      >();
      for (const [id, live] of active) {
        if (live.ended) continue;
        const found = agents.get(live.pty.pid);
        if (
          live.agentActivity &&
          ((live.observedPid && found?.pid !== live.observedPid) ||
            (found && found.agent !== live.agentActivity.agent))
        ) {
          publishActivity(id, live, live.agentActivity.agent, null, "osc");
        }
        live.observedPid = found?.pid;
        live.agent = found?.agent;
        if (found?.agent) {
          const current = store.getSession(id);
          if (current && !current.isAgentSession) {
            store.upsertSession({ ...current, isAgentSession: true });
          }
        }
        if (found?.agent !== "codex") continue;
        const current = store.getSession(id);
        if (
          current &&
          (current.titleMode === "default" ||
            !current.nativeSessionId ||
            live.agentActivity?.source !== "osc")
        )
          codex.set(found.pid, {
            id,
            live,
            cwd: current.cwd,
            writers: found.writers,
            wantTitle: current.titleMode === "default",
          });
      }
      inspectionFailed = false;
      const sessions = await readCodexSessions(codex);
      for (const [pid, { title, activity, nativeSessionId }] of sessions) {
        const target = codex.get(pid);
        if (!target || target.live.ended || running.get(target.id) !== target.live) continue;
        if (nativeSessionId) persistNativeSessionId(target.id, nativeSessionId, "detected");
        if (title) publishPromptTitle(target.id, title);
        if (activity) publishActivity(target.id, target.live, "codex", activity, "rollout");
      }
    } catch (cause) {
      if (!inspectionFailed) console.error("Could not detect Orbit terminal agents", cause);
      inspectionFailed = true;
      for (const [, live] of active) live.agent = undefined;
    } finally {
      inspecting = false;
    }
  }

  const setStatus = (
    id: string,
    status: LocalSession["status"],
    exitCode: number | null,
    error: string | null = null,
    at = Date.now(),
    closePane = false,
  ) => {
    const session = store.getSession(id);
    if (!session) return;
    store.upsertSession({
      ...session,
      status,
      exitCode,
      error,
      updatedAt: new Date(at).toISOString(),
    });
    if (closePane) store.detachSession(session);
    for (const { send } of subscriptions.get(id)?.values() ?? []) {
      send({
        type: "status",
        sessionId: id,
        status,
        exitCode,
        ...(closePane ? { closePane } : {}),
      });
    }
  };

  function makeSnapshot(live: Running): Snapshot {
    let limit = live.screen.options.scrollback ?? 5000;
    let data = live.serialize.serialize({ scrollback: limit });
    while (Buffer.byteLength(data) > SNAPSHOT_BYTES && limit > 0) {
      limit = Math.floor(limit / 2);
      data = live.serialize.serialize({ scrollback: limit });
      live.truncated = true;
    }
    if (Buffer.byteLength(data) > SNAPSHOT_BYTES) {
      data = "";
      live.truncated = true;
    }
    return {
      data,
      sequence: live.sequence,
      truncated: live.truncated,
      size: { cols: live.cols, rows: live.rows },
    };
  }

  function persist(id: string, live: Running) {
    if (live.dirty && !live.writing && store.getSession(id)) {
      store.setSnapshot(id, makeSnapshot(live));
      live.dirty = false;
    }
  }

  const snapshots = setInterval(() => {
    void refreshAgents();
    for (const [id, live] of running) {
      try {
        persist(id, live);
        if (live.ended) continue;
        if (!live.idle && Date.now() - live.lastActivity >= 4000) {
          live.idle = true;
          setStatus(id, "idle", null, null, live.lastActivity);
          live.savedActivity = live.lastActivity;
        } else if (live.lastActivity - live.savedActivity >= 2000) {
          const session = store.getSession(id);
          if (session)
            store.upsertSession({
              ...session,
              updatedAt: new Date(live.lastActivity).toISOString(),
            });
          live.savedActivity = live.lastActivity;
        }
      } catch (cause) {
        console.error("Could not persist Orbit terminal state", cause);
      }
    }
  }, 1500);
  snapshots.unref();

  function replay(id: string, sub: Subscription) {
    const live = running.get(id);
    // Serialize between parser writes so the snapshot and sequence describe the same screen.
    if (live?.writing) {
      sub.waiting = true;
      return;
    }
    const snapshot = live
      ? makeSnapshot(live)
      : (store.getSnapshot(id) ?? { sequence: 0, data: "", truncated: false });
    sub.sent = snapshot.sequence;
    sub.acked = snapshot.sequence - 1;
    sub.waiting = false;
    sub.send({ type: "snapshot", sessionId: id, ...snapshot });
  }

  function flush(id: string, live: Running) {
    clearTimeout(live.flushTimer);
    live.flushTimer = undefined;
    if (live.writing) return;
    if (!live.pending) {
      const resize = live.resize;
      live.resize = undefined;
      if (resize && !live.ended && (live.cols !== resize.cols || live.rows !== resize.rows)) {
        // Apply the new grid between PTY output batches, including for remote renderers.
        live.screen.resize(resize.cols, resize.rows);
        live.cols = resize.cols;
        live.rows = resize.rows;
        for (const sub of subscriptions.get(id)?.values() ?? [])
          if (!sub.waiting) sub.send({ type: "geometry", sessionId: id, ...resize });
        live.pty.resize(resize.cols, resize.rows);
        live.dirty = true;
      }
      live.drain?.();
      return;
    }
    // A UTF-16 unit uses at most three UTF-8 bytes; keep surrogate pairs together.
    let end = Math.min(live.pending.length, Math.floor(FRAME_BYTES / 3));
    if (/[\uD800-\uDBFF]/.test(live.pending.charAt(end - 1))) end++;
    const data = live.pending.slice(0, end);
    live.pending = live.pending.slice(end);
    live.writing = true;
    const buffer = live.screen.buffer.normal;
    const previousBase = buffer.baseY;
    const previousLine = buffer.getLine(0);
    live.screen.write(data, () => {
      live.writing = false;
      live.dirty = true;
      const maxScroll = live.screen.options.scrollback ?? 5000;
      if (
        buffer.baseY >= maxScroll &&
        previousBase >= maxScroll &&
        previousLine !== buffer.getLine(0)
      )
        live.truncated = true;
      const sequence = ++live.sequence;
      for (const sub of subscriptions.get(id)?.values() ?? []) {
        if (sub.waiting && sub.acked >= sub.sent) replay(id, sub);
        else if (!sub.waiting && sub.sent - sub.acked < ACK_WINDOW) {
          sub.sent = sequence;
          sub.send({ type: "output", sessionId: id, sequence, data });
        } else sub.waiting = true;
      }
      if (live.paused && live.pending.length < LOW_WATER && !live.ended) {
        live.pty.resume();
        live.paused = false;
      }
      if (live.pending.length >= FRAME_BYTES || live.ended || (!live.pending && live.resize))
        flush(id, live);
      else if (live.pending) scheduleFlush(id, live);
      else live.drain?.();
    });
  }

  function scheduleFlush(id: string, live: Running) {
    live.flushTimer ??= setTimeout(() => flush(id, live), 12);
  }

  function activity(id: string, live: Running) {
    live.lastActivity = Date.now();
    if (live.idle) {
      live.idle = false;
      live.savedActivity = live.lastActivity;
      setStatus(id, "running", null, null, live.lastActivity);
    }
  }

  function finish(id: string, live: Running, code: number | null, signal?: number) {
    if (live.ended) return;
    live.ended = true;
    if (live.agentActivity) publishActivity(id, live, live.agentActivity.agent, null, "osc");
    live.drain = () => {
      live.drain = undefined;
      try {
        persist(id, live);
        const shell = store.getSession(id)?.preset === "shell";
        const closePane = shell && !signal && code !== null && (code === 0 || live.hasInput);
        const error = signal
          ? `Stopped by signal ${signal}`
          : shell && code && !live.hasInput
            ? `Shell exited with code ${code} before receiving input`
            : null;
        setStatus(id, "exited", code, error, Date.now(), closePane);
      } finally {
        live.screen.dispose();
        running.delete(id);
      }
    };
    flush(id, live);
  }

  async function spawn(
    session: LocalSession,
    cols = 100,
    rows = 30,
    options?: {
      readonly initialPrompt?: string | undefined;
      readonly assignedSessionId?: string | undefined;
      readonly presetOverride?: LocalSession["preset"] | undefined;
      readonly resumeOverride?: LocalSession["resume"] | undefined;
    },
  ) {
    if (closing) fail("Orbit runtime is shutting down", 503);
    if (running.has(session.id) || starting.has(session.id))
      fail("Session is already running", 409);
    if (running.size + starting.size >= 32) fail("Orbit supports up to 32 live terminals", 409);
    starting.add(session.id);
    const { id } = session;
    const effectivePreset = options?.presetOverride ?? session.preset;
    const effectiveResume = options?.resumeOverride ?? session.resume;
    try {
      const preferences = store.getPreferences();
      const { executable, args } = launchConfig(
        preferences,
        effectivePreset,
        session.command,
        effectiveResume,
        {
          initialPrompt: options?.initialPrompt,
          assignedSessionId: options?.assignedSessionId,
        },
      );
      const file = await findExecutable(executable);
      if (!file) return fail(`Executable not found on PATH: ${executable}`, 422);
      const program = basename(file).replace(/\.exe$/i, "");
      let launchArgs = args;
      if (effectivePreset === "shell") {
        await Promise.all([preparePromptHook("claude"), preparePromptHook("antigravity")]);
      } else if (effectivePreset === "antigravity" && ["agy", "antigravity"].includes(program)) {
        await preparePromptHook("antigravity");
      } else if (effectivePreset === "claude" && program === "claude") {
        const installed = await preparePromptHook("claude");
        if (!installed) launchArgs = claudePromptArgs(args);
      }
      const priorOpencodeIds =
        effectivePreset === "opencode" && !session.nativeSessionId && !effectiveResume?.id
          ? await listOpencodeSessionIds(file, session.cwd)
          : null;
      if (closing) fail("Orbit runtime is shutting down", 503);
      cols = boundedSize(cols, 100, 400);
      rows = boundedSize(rows, 30, 160);
      const promptToken = randomUUID();
      const pty = NodePty.spawn(file, launchArgs, {
        name: "xterm-256color",
        cwd: session.cwd,
        cols,
        rows,
        env: {
          ...terminalEnv(),
          ORBIT_PROMPT_PORT: String(port),
          ORBIT_PROMPT_SESSION: id,
          ORBIT_PROMPT_TOKEN: promptToken,
        },
      });
      const history = store.getSnapshot(id);
      const live = createRunning(pty, history, cols, rows, preferences.scrollback, promptToken);
      running.set(id, live);
      const presetAgent =
        session.preset === "shell" || session.preset === "custom" ? undefined : session.preset;
      let replaying = Boolean(history?.data);
      live.screen.parser.registerOscHandler(7501, (body) => {
        if (live.ended || replaying) return true;
        const report = programActivity(
          body,
          live.agent ?? presetAgent ?? live.agentActivity?.agent,
        );
        if (report?.type === "query") live.pty.write(statusQueryReply);
        else if (report?.type === "report")
          publishActivity(id, live, report.agent, report.activity, "osc");
        else if (report?.type === "idle" && live.agentActivity?.source === "osc") {
          if (live.agentActivity.value === "working")
            publishActivity(id, live, report.agent, "done", "osc");
          else if (live.agentActivity.value === "waiting")
            publishActivity(id, live, report.agent, null, "osc");
        }
        return true;
      });
      setStatus(id, "running", null);
      pty.onData((data) => {
        if (live.ended) return;
        live.received += Buffer.byteLength(data);
        if (live.received > SNAPSHOT_BYTES) live.truncated = true;
        live.pending += data;
        if (live.pending.length >= HIGH_WATER && !live.paused) {
          pty.pause();
          live.paused = true;
        }
        activity(id, live);
        if (live.pending.length >= FRAME_BYTES && !live.writing) flush(id, live);
        else scheduleFlush(id, live);
      });
      pty.onExit(({ exitCode, signal }) => {
        if (!live.stop && process.platform !== "win32") {
          live.stop = stopProcessTree(pty).catch((cause: unknown) => {
            console.error("Could not clean up Orbit terminal descendants", cause);
          });
        }
        finish(id, live, exitCode, signal);
      });
      activity(id, live);
      if (priorOpencodeIds !== null) {
        const probe = setTimeout(() => {
          void (async () => {
            const current = store.getSession(id);
            if (!current || current.nativeSessionId) return;
            const after = await listOpencodeSessionIds(file, session.cwd);
            if (!after) return;
            const added = after.filter((entry) => !priorOpencodeIds.includes(entry));
            if (added.length === 1 && added[0]) persistNativeSessionId(id, added[0], "detected");
          })();
        }, 4000);
        probe.unref();
      }
      // A fresh process starts on a clean screen while leaving its prior output in scrollback.
      if (history?.data) {
        live.writing = true;
        if (history.size) live.screen.resize(history.size.cols, history.size.rows);
        live.screen.write(history.data + "\r\n\x1b[0m", () => {
          replaying = false;
          live.screen.resize(cols, rows);
          live.writing = false;
          for (const sub of subscriptions.get(id)?.values() ?? []) replay(id, sub);
          flush(id, live);
        });
      } else {
        for (const sub of subscriptions.get(id)?.values() ?? []) replay(id, sub);
      }
    } catch (cause) {
      setStatus(id, "error", null, cause instanceof Error ? cause.message : String(cause));
    } finally {
      starting.delete(id);
    }
    return store.getSession(id);
  }

  async function stop(id: string) {
    const live = running.get(id);
    if (!live) return;
    live.stop ??= stopProcessTree(live.pty);
    await live.stop;
    finish(id, live, null);
    while (running.get(id) === live) await new Promise<void>((resolve) => setTimeout(resolve, 5));
  }

  function frame(send: Send, value: TerminalClientFrame) {
    const { sessionId: id } = value;
    if (value.type === "attach") {
      if (!store.getSession(id)) fail("Session not found", 404);
      const existing = subscriptions.get(id) ?? new Map<Send, Subscription>();
      subscriptions.set(id, existing);
      const sub = { sent: 0, acked: 0, waiting: false, send };
      existing.set(send, sub);
      replay(id, sub);
      return;
    }
    const existing = subscriptions.get(id);
    const sub = existing?.get(send);
    if (!sub) return fail("Attach to the session first", 403);
    if (value.type === "detach") {
      existing?.delete(send);
      if (!existing?.size) subscriptions.delete(id);
      return;
    }
    if (value.type === "ack") {
      if (!Number.isSafeInteger(value.sequence) || value.sequence < 0 || value.sequence > sub.sent)
        return fail("Invalid acknowledgement");
      sub.acked = Math.max(sub.acked, value.sequence);
      if (sub.waiting && sub.acked >= sub.sent) replay(id, sub);
      return;
    }
    const live = running.get(id);
    if (!live || live.ended) return;
    if (value.type === "input") {
      if (Buffer.byteLength(value.data) > FRAME_BYTES) return fail("Input exceeds 64 KiB");
      live.hasInput = true;
      activity(id, live);
      live.pty.write(value.data);
      return;
    }
    const cols = boundedSize(value.cols, 0, 400);
    const rows = boundedSize(value.rows, 0, 160);
    if (!cols || !rows) return fail("Invalid terminal dimensions");
    live.resize = { cols, rows };
    flush(id, live);
  }

  function persistNativeSessionId(
    id: string,
    nativeSessionId: string,
    source: "assigned" | "detected" | "manual",
  ) {
    if (!/^[a-zA-Z0-9_-]{8,128}$/.test(nativeSessionId)) return;
    const session = store.getSession(id);
    if (!session || session.nativeSessionId) return;
    store.upsertSession({
      ...session,
      isAgentSession: true,
      nativeSessionId,
      nativeSessionSource: source,
    });
  }

  function publishPromptTitle(id: string, title: string) {
    const session = store.getSession(id);
    if (session?.titleMode !== "default") return;
    store.upsertSession({ ...session, title, titleMode: "prompt" });
    for (const { send } of subscriptions.get(id)?.values() ?? [])
      send({
        type: "status",
        sessionId: id,
        status: session.status,
        exitCode: session.exitCode,
        title,
      });
  }

  return {
    spawn,
    stop,
    frame,
    count: () => running.size,
    applyHookEvent: async ({
      sessionId: id,
      token,
      title: raw,
      provider,
      cwd,
      activity,
      nativeSessionId,
    }: typeof TerminalHookEvent.Type) => {
      const live = running.get(id);
      if (!live || live.ended || token !== live.promptToken)
        return fail("Terminal hook is outside the active session", 403);
      const session = store.getSession(id);
      if (!session) return fail("Terminal session not found", 404);
      if ((activity !== undefined || nativeSessionId !== undefined) && !provider)
        return fail("Agent event requires a provider", 400);
      if (provider) {
        const agent =
          live.agent ??
          (session.preset === provider
            ? provider
            : (await inspectTerminalAgents(new Set([live.pty.pid]))).get(live.pty.pid)?.agent);
        if (agent !== provider) return fail("Terminal hook does not match the active agent", 403);
        if (cwd) {
          const project = store.getProject(session.projectId);
          if (!project) return fail("Project not found", 404);
          await scopedTerminalDirectory(session.worktreePath ?? project.repoPath, cwd);
        }
      }
      if (live.ended || running.get(id) !== live) return;
      if (provider && nativeSessionId) persistNativeSessionId(id, nativeSessionId, "detected");
      if (provider && activity !== undefined) publishActivity(id, live, provider, activity, "hook");
      const title = raw && raw.length <= 128 ? titleFromPrompt(raw) : undefined;
      if (title && session.titleMode === "default") publishPromptTitle(id, title);
    },
    agent: (id: string) => running.get(id)?.agent ?? running.get(id)?.agentActivity?.agent,
    activity: (id: string) => running.get(id)?.agentActivity?.value,
    subscribeActivity: (send: Send) => activitySubscribers.add(send),
    directory: (id: string) => {
      const live = running.get(id);
      return live && !live.ended ? terminalDirectory(live.pty.pid) : Promise.resolve(null);
    },
    busy: (id: string) => running.has(id) || starting.has(id),
    disconnect: (send: Send) => {
      activitySubscribers.delete(send);
      for (const [id, all] of subscriptions) {
        all.delete(send);
        if (!all.size) subscriptions.delete(id);
      }
    },
    close: async () => {
      closing = true;
      clearInterval(snapshots);
      const outcomes = await Promise.allSettled([...running.keys()].map(stop));
      for (const outcome of outcomes) {
        if (outcome.status === "rejected")
          console.error("Could not stop Orbit terminal", outcome.reason);
      }
    },
  };
}

export type TerminalManager = ReturnType<typeof createTerminalManager>;
