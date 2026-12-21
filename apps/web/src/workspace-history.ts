export type WorkspaceLocation = { projectId: string; path: string | null };
export type WorkspaceHistory = { entries: ReadonlyArray<WorkspaceLocation>; cursor: number };

const maxEntries = 100;
export const emptyHistory: WorkspaceHistory = { entries: [], cursor: -1 };
export const workspaceKey = (id: string, path: string | null) => JSON.stringify([id, path]);

const sameWorkspace = (a: WorkspaceLocation | undefined, b: WorkspaceLocation) =>
  a?.projectId === b.projectId && a.path === b.path;

export function visitWorkspace(
  history: WorkspaceHistory,
  previous: WorkspaceLocation | null,
  next: WorkspaceLocation,
): WorkspaceHistory {
  let entries = history.entries;
  const current = entries[history.cursor];
  if (sameWorkspace(current, next)) return history;
  entries = entries.slice(0, history.cursor + 1);
  if (previous && !sameWorkspace(current, previous)) entries = [...entries, previous];
  if (!sameWorkspace(entries.at(-1), next)) entries = [...entries, next];
  entries = entries.slice(-maxEntries);
  return { entries, cursor: entries.length - 1 };
}

export function historyDestination(
  history: WorkspaceHistory,
  direction: -1 | 1,
  valid: (entry: WorkspaceLocation) => boolean,
) {
  for (
    let index = history.cursor + direction;
    index >= 0 && index < history.entries.length;
    index += direction
  ) {
    const entry = history.entries[index];
    if (entry && valid(entry)) return { entry, index };
  }
  return null;
}
