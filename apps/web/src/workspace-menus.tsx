import { ade } from "@orbit/client-runtime/ade";
import type { GitStatus, LocalProject, LocalSession, Worktree } from "@orbit/contracts/ade";
import { isTaskAgentSession } from "@orbit/contracts/tasks";
import { Archive, Pin } from "lucide-react";
import { isLive, sessionPreset, presetName, type ActionItem } from "./chrome.tsx";
import { moveItems } from "./sidebar.tsx";
import type { LaunchRequest, Overlay } from "./workspace-dialogs.tsx";

function ordering<A extends { id: string; pinned: boolean }>(
  all: ReadonlyArray<A>,
  current: A,
  step: number,
  save: (id: string, index: number) => Promise<unknown>,
) {
  const group = all.filter((item) => item.pinned === current.pinned);
  const index = group.findIndex((item) => item.id === current.id);
  if (index < 0 || index + step < 0 || index + step >= group.length) return Promise.resolve([]);
  group.splice(index, 1);
  group.splice(index + step, 0, current);
  return Promise.all(group.map((item, order) => save(item.id, order)));
}

export function workspaceMenus({
  projects,
  sessions,
  repositories,
  refresh,
  refreshGit,
  select,
  run,
  showSession,
  launch,
  launchIn,
  restart,
  requestResume,
  requestClose,
  onOpenTask,
  setOverlay,
}: {
  projects: ReadonlyArray<LocalProject>;
  sessions: ReadonlyArray<LocalSession>;
  repositories: Readonly<Record<string, GitStatus>>;
  refresh: () => Promise<void>;
  refreshGit: () => void;
  select: (id: string, path: string | null) => void;
  run: (result: Promise<unknown>) => void;
  showSession: (session: LocalSession) => Promise<void>;
  launch: (request: LaunchRequest) => Promise<void>;
  launchIn: (project: LocalProject, path: string | null) => void;
  restart: (session: LocalSession) => void;
  requestResume: (preset: "codex" | "antigravity", session: LocalSession) => void;
  requestClose: (session: LocalSession) => void;
  onOpenTask: (taskId: string) => void;
  setOverlay: (overlay: Overlay) => void;
}) {
  const patchProject = (item: LocalProject, patch: Parameters<typeof ade.patchProject>[1]) =>
    run(ade.patchProject(item.id, patch).then(() => refresh()));
  return {
    projectMenu: (item: LocalProject): ReadonlyArray<ActionItem> => [
      ...(item.archived
        ? [
            {
              label: "Restore project",
              icon: <Archive />,
              run: () => patchProject(item, { archived: false }),
            },
          ]
        : [
            {
              label: "New terminal session",
              run: () => launchIn(item, null),
            },
            {
              label: "Create worktree",
              disabled: !repositories[item.id]?.repository,
              run: () => setOverlay({ type: "worktree", project: item }),
            },
            {
              label: "Edit project",
              run: () => setOverlay({ type: "project", project: item }),
            },
            {
              label: item.pinned ? "Unpin project" : "Pin project",
              icon: <Pin />,
              run: () => patchProject(item, { pinned: !item.pinned }),
            },
            ...moveItems((step) =>
              run(
                ordering(
                  projects.filter((value) => !value.archived),
                  item,
                  step,
                  (id, position) => ade.patchProject(id, { position }),
                ).then(() => refresh()),
              ),
            ),
            {
              label: "Archive project",
              run: () => patchProject(item, { archived: true }),
            },
          ]),
      {
        label: "Remove project",
        danger: true,
        run: () =>
          setOverlay({
            type: "confirm",
            title: "Remove " + item.name,
            description:
              "This removes the project, sessions, and layouts from Orbit and stops its terminals. The folder and Git worktrees stay on disk.",
            label: "Remove project",
            run: async () => {
              await ade.deleteProject(item.id);
              await refresh();
            },
          }),
      },
    ],
    worktreeMenu: (item: LocalProject, tree: Worktree): ReadonlyArray<ActionItem> => [
      { label: "Jump to worktree", run: () => select(item.id, tree.path) },
      {
        label: "New terminal here",
        run: () => launchIn(item, tree.path),
      },
      {
        label: "Remove worktree",
        danger: true,
        disabled: tree.primary || tree.locked,
        run: () =>
          setOverlay({
            type: "confirm",
            title: "Remove worktree",
            label: "Remove worktree",
            description: `Remove the Git checkout at ${tree.path}? Git will refuse if it contains changes.`,
            run: async () => {
              await ade.removeWorktree(item.id, tree.path, false);
              select(item.id, null);
              refreshGit();
            },
          }),
      },
      {
        label: "Force remove worktree",
        danger: true,
        disabled: tree.primary || tree.locked,
        run: () =>
          setOverlay({
            type: "confirm",
            title: "Force remove worktree",
            label: "Discard changes and remove",
            description: `This permanently deletes the checkout and any uncommitted files at ${tree.path}.`,
            run: async () => {
              await ade.removeWorktree(item.id, tree.path, true);
              select(item.id, null);
              refreshGit();
            },
          }),
      },
    ],
    sessionMenu: (item: LocalSession): ReadonlyArray<ActionItem> => {
      const preset = sessionPreset(item);
      const isAgent = isTaskAgentSession(item);
      const live = isLive(item);
      return [
        { label: "Focus in workspace", run: () => run(showSession(item)) },
        {
          label: "Session details",
          run: () => setOverlay({ type: "session", session: item }),
        },
        ...(item.linkedTaskId
          ? [
              {
                label: `Open task ${item.linkedTaskId}`,
                run: () => onOpenTask(item.linkedTaskId!),
              },
              {
                label: "Unlink task",
                run: () =>
                  run(ade.unlinkTaskSession(item.linkedTaskId!, item.id).then(() => refresh())),
              },
            ]
          : isAgent
            ? [
                {
                  label: "Create task from session",
                  run: () =>
                    run(
                      ade.createTaskFromSession(item.id, {}).then(async (result) => {
                        await refresh();
                        onOpenTask(result.task.id);
                      }),
                    ),
                },
              ]
            : []),
        {
          label: "Duplicate session",
          run: () => {
            const parent = projects.find((value) => value.id === item.projectId);
            if (parent)
              run(
                launch({
                  project: parent,
                  path: item.worktreePath,
                  preset: item.preset,
                  title: item.title + " copy",
                  ...(item.command ? { command: item.command } : {}),
                }),
              );
          },
        },
        ...(isAgent && !live
          ? [
              {
                label: `Resume ${presetName[preset]}`,
                run: () =>
                  item.nativeSessionId || item.resume?.id
                    ? run(
                        ade
                          .resumeSession(item.id)
                          .then((resumed) => refresh().then(() => showSession(resumed))),
                      )
                    : preset === "codex" || preset === "antigravity"
                      ? requestResume(preset, item)
                      : onOpenTask(item.linkedTaskId ?? ""),
              },
            ]
          : preset === "codex" || preset === "antigravity"
            ? [{ label: `Resume ${presetName[preset]}`, run: () => requestResume(preset, item) }]
            : []),
        ...(live
          ? [
              {
                label: "Stop session",
                run: () => run(ade.stopSession(item.id).then(() => refresh())),
              },
            ]
          : [{ label: "Restart session", run: () => restart(item) }]),
        ...(!live && isAgent
          ? [
              {
                label: item.archived ? "Restore session" : "Archive session",
                run: () => run(ade.archiveSession(item.id, !item.archived).then(() => refresh())),
              },
            ]
          : []),
        {
          label: item.pinned ? "Unpin session" : "Pin session",
          run: () => run(ade.patchSession(item.id, { pinned: !item.pinned }).then(() => refresh())),
        },
        ...moveItems((step) =>
          run(
            ordering(
              sessions.filter((value) => value.projectId === item.projectId),
              item,
              step,
              (id, position) => ade.patchSession(id, { position }),
            ).then(() => refresh()),
          ),
        ),
        { label: "Close session", danger: true, run: () => requestClose(item) },
      ];
    },
  };
}
