import { ade, errorMessage } from "@orbit/client-runtime/ade";
import {
  terminalTransport,
  type ConnectionState,
  type TerminalTransport,
} from "@orbit/client-runtime/terminals";
import {
  defaultPreferences,
  type AdeState,
  type GitStatus,
  type Layout,
  type LocalProject,
  type Preferences,
} from "@orbit/contracts/ade";
import { useCallback, useEffect, useRef, useState } from "react";

import { removeTerminalSessions } from "@orbit/contracts/layout";
import { workspaceKey } from "./workspace-history.ts";

export const emptyLayout: Layout = { root: null, focus: null };

export function useWorkspace(onError: (message: string) => void) {
  const [state, setState] = useState<AdeState | null>(null);
  const [error, setError] = useState("");
  const [preferences, setPreferences] = useState<Preferences>(defaultPreferences);
  const [transport, setTransport] = useState<TerminalTransport | null>(null);
  const [connection, setConnection] = useState<ConnectionState>("connecting");
  const [layouts, setLayouts] = useState<Readonly<Record<string, Layout>>>({});
  const layoutCache = useRef(new Map<string, Layout>());
  const layoutLoads = useRef(new Map<string, Promise<Layout>>());
  const layoutWrites = useRef(new Map<string, Promise<unknown>>());
  const preferenceQueue = useRef(Promise.resolve());
  const pendingPreferences = useRef(0);
  const prefs = useRef<Preferences>(defaultPreferences);
  const version = useRef(0);
  const detachPanes = useCallback((ids: ReadonlySet<string>) => {
    const changed: Record<string, Layout> = {};
    for (const [key, layout] of layoutCache.current) {
      const next = removeTerminalSessions(layout, ids);
      if (next === layout) continue;
      layoutCache.current.set(key, next);
      changed[key] = next;
    }
    if (Object.keys(changed).length) setLayouts((old) => ({ ...old, ...changed }));
  }, []);
  const previousSessions = useRef<AdeState["sessions"]>([]);

  const refresh = useCallback(
    async (signal?: AbortSignal) => {
      const ticket = ++version.current;
      try {
        const value = await ade.state(signal);
        if (signal?.aborted || ticket !== version.current) return;
        const previous = new Map(previousSessions.current.map((item) => [item.id, item]));
        const ended = value.sessions.filter((item) => {
          const before = previous.get(item.id);
          return (
            before &&
            before.preset === "shell" &&
            (before.status === "idle" || before.status === "running") &&
            item.status === "exited" &&
            item.exitCode !== null &&
            !item.error
          );
        });
        previousSessions.current = value.sessions;
        if (ended.length) detachPanes(new Set(ended.map((item) => item.id)));
        setState(value);
        setError("");
        if (!pendingPreferences.current) {
          prefs.current = value.preferences;
          setPreferences(value.preferences);
        }
      } catch (cause) {
        if (!signal?.aborted && ticket === version.current) setError(errorMessage(cause));
        throw cause;
      }
    },
    [detachPanes],
  );
  useEffect(() => {
    const controller = new AbortController();
    const poll = () =>
      void refresh(controller.signal).catch(() => {
        // The refresh function exposes failures in the connection banner.
      });
    poll();
    const timer = setInterval(poll, 2000);
    return () => {
      clearInterval(timer);
      controller.abort();
    };
  }, [refresh]);

  useEffect(() => {
    const value = terminalTransport(setConnection, onError, (frame) => {
      if (frame.type === "agent-activity") {
        // A parallel HTTP poll may have captured the state before this event.
        version.current++;
        setState(
          (old) =>
            old && {
              ...old,
              sessions: old.sessions.map((session) =>
                session.id === frame.sessionId
                  ? { ...session, detectedAgent: frame.agent, agentActivity: frame.activity }
                  : session,
              ),
            },
        );
        return;
      }
      if (frame.closePane) {
        detachPanes(new Set([frame.sessionId]));
        previousSessions.current = previousSessions.current.map((session) =>
          session.id === frame.sessionId ? { ...session, status: "exited" } : session,
        );
      }
      setState((old) =>
        old
          ? {
              ...old,
              sessions: old.sessions.map((session) =>
                session.id === frame.sessionId
                  ? {
                      ...session,
                      status: frame.status,
                      exitCode: frame.exitCode,
                      ...((frame.status === "exited" || frame.status === "error") && {
                        agentActivity: null,
                      }),
                      ...(frame.title ? { title: frame.title, titleMode: "prompt" as const } : {}),
                      error: frame.status === "running" ? null : session.error,
                    }
                  : session,
              ),
            }
          : old,
      );
    });
    setTransport(value);
    return () => value.dispose();
  }, [detachPanes, onError]);

  const savePreferences = useCallback((patch: Partial<Preferences>) => {
    pendingPreferences.current++;
    const next = { ...prefs.current, ...patch };
    prefs.current = next;
    setPreferences(next);
    const work = preferenceQueue.current
      .then(() => ade.savePreferences(next))
      .then(() => undefined);
    preferenceQueue.current = work.catch(() => undefined);
    return work.finally(() => {
      pendingPreferences.current--;
    });
  }, []);

  const getLayout = useCallback((id: string, path: string | null) => {
    const key = workspaceKey(id, path);
    const cached = layoutCache.current.get(key);
    if (cached) return Promise.resolve(cached);
    const existing = layoutLoads.current.get(key);
    if (existing) return existing;
    const pending = ade
      .layout(id, path)
      .then((value) => {
        layoutCache.current.set(key, value);
        setLayouts((previous) => ({ ...previous, [key]: value }));
        return value;
      })
      .finally(() => layoutLoads.current.delete(key));
    layoutLoads.current.set(key, pending);
    return pending;
  }, []);

  const updateLayout = useCallback(
    async (id: string, path: string | null, change: (old: Layout) => Layout) => {
      const key = workspaceKey(id, path);
      await getLayout(id, path);
      const old = layoutCache.current.get(key) ?? emptyLayout;
      const next = change(old);
      if (next === old) return;
      layoutCache.current.set(key, next);
      setLayouts((previous) => ({ ...previous, [key]: next }));
      const chain = layoutWrites.current.get(key) ?? Promise.resolve();
      const written = chain.catch(() => undefined).then(() => ade.saveLayout(id, next, path));
      layoutWrites.current.set(key, written);
      try {
        await written;
      } catch (cause) {
        if (layoutCache.current.get(key) === next) {
          // A rejected layout can reference a session closed from another renderer.
          layoutCache.current.delete(key);
          await getLayout(id, path);
        }
        throw cause;
      } finally {
        if (layoutWrites.current.get(key) === written) layoutWrites.current.delete(key);
      }
    },
    [getLayout],
  );
  return {
    state,
    error,
    preferences,
    refresh,
    savePreferences,
    transport,
    connection,
    layouts,
    getLayout,
    updateLayout,
  };
}

export function useGit(
  projects: ReadonlyArray<LocalProject>,
  projectId: string | null,
  path: string | null,
) {
  const [registry, setRegistry] = useState<Readonly<Record<string, GitStatus>>>({});
  const [target, setTarget] = useState<{ key: string; value?: GitStatus; error?: string }>();
  const [version, setVersion] = useState(0);
  const activeIds = projects
    .filter((project) => !project.archived)
    .map((project) => project.id)
    .join(",");
  useEffect(() => {
    const controller = new AbortController();
    let working = false;
    async function poll() {
      if (working) return;
      working = true;
      const ids = activeIds.split(",").filter(Boolean);
      for (let index = 0; index < ids.length && !controller.signal.aborted; index += 4) {
        await Promise.all(
          ids.slice(index, index + 4).map(async (id) => {
            try {
              const value = await ade.git(id, null, controller.signal);
              if (!controller.signal.aborted) setRegistry((old) => ({ ...old, [id]: value }));
            } catch {
              // Individual project errors are surfaced when that project is selected.
            }
          }),
        );
      }
      working = false;
    }
    void poll();
    const timer = setInterval(() => void poll(), 12000);
    return () => {
      clearInterval(timer);
      controller.abort();
    };
  }, [activeIds, version]);

  const key = [projectId, path].join("::");
  useEffect(() => {
    if (!projectId) return;
    const controller = new AbortController();
    let working = false;
    const poll = () => {
      if (working) return;
      working = true;
      void ade
        .git(projectId, path, controller.signal)
        .then(
          (value) => {
            if (!controller.signal.aborted) setTarget({ key, value });
          },
          (cause: unknown) => {
            if (!controller.signal.aborted) setTarget({ key, error: errorMessage(cause) });
          },
        )
        .finally(() => {
          working = false;
        });
    };
    poll();
    const timer = setInterval(poll, 4500);
    return () => {
      clearInterval(timer);
      controller.abort();
    };
  }, [projectId, path, key, version]);

  return {
    registry,
    data: target?.key === key ? target.value : undefined,
    error: target?.key === key ? (target.error ?? "") : "",
    refresh: () => setVersion((value) => value + 1),
  };
}
