import { SerializeAddon } from "@xterm/addon-serialize";
import { Unicode11Addon } from "@xterm/addon-unicode11";
import Headless from "@xterm/headless";
import * as NodePty from "node-pty";
import type { IPty } from "node-pty";
import { randomUUID } from "node:crypto";
import { titleFromPrompt } from "./prompt-title.ts";
import type { LocalSession, TerminalAgent } from "@orbit/contracts/ade";
import type { TerminalClientFrame, TerminalServerFrame } from "@orbit/contracts/domain";
import { fail } from "./failure.ts";
import {
  findExecutable,
  launchConfig,
  stopProcessTree,
  terminalDirectory,
  terminalEnv,
} from "./processes.ts";
import type { LocalStore, Snapshot } from "./storage.ts";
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
  };
}

export function createTerminalManager(store: LocalStore, port = 4170) {
  const running = new Map<string, Running>();
  const subscriptions = new Map<string, Map<Send, Subscription>>();
  const starting = new Set<string>();
  let closing = false;
  let inspecting = false;
  let inspectionFailed = false;

  async function refreshAgents() {
    if (inspecting || closing || !running.size) return;
    inspecting = true;
    const active = [...running.values()].filter((live) => !live.ended);
    try {
      const agents = await inspectTerminalAgents(new Set(active.map((live) => live.pty.pid)));
      for (const live of active) live.agent = agents.get(live.pty.pid);
      inspectionFailed = false;
    } catch (cause) {
      if (!inspectionFailed) console.error("Could not detect Orbit terminal agents", cause);
      inspectionFailed = true;
      for (const live of active) live.agent = undefined;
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
    return { data, sequence: live.sequence, truncated: live.truncated };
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
      if (live.pending.length >= FRAME_BYTES || live.ended) flush(id, live);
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

  async function spawn(session: LocalSession, cols = 100, rows = 30) {
    if (closing) fail("Orbit runtime is shutting down", 503);
    if (running.has(session.id) || starting.has(session.id))
      fail("Session is already running", 409);
    if (running.size + starting.size >= 32) fail("Orbit supports up to 32 live terminals", 409);
    starting.add(session.id);
    const { id } = session;
    try {
      const preferences = store.getPreferences();
      const { executable, args } = launchConfig(
        preferences,
        session.preset,
        session.command,
        session.resume,
      );
      const file = await findExecutable(executable);
      if (!file) return fail(`Executable not found on PATH: ${executable}`, 422);
      if (closing) fail("Orbit runtime is shutting down", 503);
      cols = boundedSize(cols, 100, 400);
      rows = boundedSize(rows, 30, 160);
      const promptToken = randomUUID();
      const pty = NodePty.spawn(file, args, {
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
      // A fresh process starts on a clean screen while leaving its prior output in scrollback.
      if (history?.data) {
        live.writing = true;
        live.screen.write(history.data + "\r\n\x1b[0m", () => {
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
    if (live.cols === cols && live.rows === rows) return;
    live.pty.resize(cols, rows);
    live.cols = cols;
    live.rows = rows;
    live.screen.resize(cols, rows);
    live.dirty = true;
  }

  return {
    spawn,
    stop,
    frame,
    count: () => running.size,
    setPromptTitle: (id: string, token: string, raw: string) => {
      const live = running.get(id);
      if (!live || live.ended || token !== live.promptToken)
        return fail("Terminal hook is outside the active session", 403);
      const session = store.getSession(id);
      if (session?.titleMode !== "default") return;
      const title = raw.length <= 128 ? titleFromPrompt(raw) : undefined;
      if (!title) return;
      store.upsertSession({ ...session, title, titleMode: "prompt" });
      for (const { send } of subscriptions.get(id)?.values() ?? [])
        send({
          type: "status",
          sessionId: id,
          status: session.status,
          exitCode: session.exitCode,
          title,
        });
    },
    agent: (id: string) => running.get(id)?.agent,
    directory: (id: string) => {
      const live = running.get(id);
      return live && !live.ended ? terminalDirectory(live.pty.pid) : Promise.resolve(null);
    },
    busy: (id: string) => running.has(id) || starting.has(id),
    disconnect: (send: Send) => {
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
