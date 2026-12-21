import { ade, errorMessage } from "@orbit/client-runtime/ade";
import type { GitStatus, LocalProject } from "@orbit/contracts/ade";
import { FileCode2, GitBranch, GitFork, Minus, Plus, RefreshCw, X } from "lucide-react";
import { useEffect, useState } from "react";
import { BranchTag } from "./sidebar.tsx";
import { IconButton } from "./chrome.tsx";
import { Button } from "@orbit/ui/button";

export type DiffSelection = { file: string; staged: boolean };
type Props = {
  project: LocalProject | undefined;
  data: GitStatus | undefined;
  path: string | null;
  error: string;
  selection: DiffSelection | null;
  onSelect: (value: DiffSelection | null) => void;
  onRefresh: () => void;
  onCreate: () => void;
  onClose: () => void;
};

export function GitDrawer({
  project,
  data,
  path,
  error,
  selection,
  onSelect,
  onRefresh,
  onCreate,
  onClose,
}: Props) {
  const [diff, setDiff] = useState("");
  const [diffError, setDiffError] = useState("");
  const [mutationError, setMutationError] = useState("");
  const [pending, setPending] = useState<string | null>(null);
  const [page, setPage] = useState(0);
  const selectionFile = selection?.file;
  const selectionStaged = selection?.staged;
  const projectId = project?.id;
  useEffect(() => {
    setPage(0);
    setDiff("");
    setDiffError("");
    if (!projectId || !selectionFile || selectionStaged === undefined) return;
    let current = true;
    void ade
      .diff(projectId, { ...(path ? { path } : {}), file: selectionFile, staged: selectionStaged })
      .then(
        (value) => {
          if (current) setDiff(value.text || "No textual changes");
        },
        (cause: unknown) => {
          if (current) setDiffError(errorMessage(cause));
        },
      );
    return () => {
      current = false;
    };
  }, [projectId, path, selectionFile, selectionStaged]);

  function stage(file: string, staged: boolean) {
    if (!projectId) return;
    setPending(file);
    setMutationError("");
    void ade
      .stage(projectId, { ...(path ? { path } : {}), file, staged })
      .then(
        () => {
          onSelect(null);
          onRefresh();
        },
        (cause: unknown) => setMutationError(errorMessage(cause)),
      )
      .finally(() => setPending(null));
  }

  const groups = [
    {
      label: "Staged",
      staged: true,
      files: data?.files.filter((file) => ![" ", "?"].includes(file.index)) ?? [],
    },
    {
      label: "Changes",
      staged: false,
      files: data?.files.filter((file) => file.worktree !== " " && file.index !== "?") ?? [],
    },
    {
      label: "Untracked",
      staged: false,
      files: data?.files.filter((file) => file.index === "?") ?? [],
    },
  ];
  const lines = diff.split("\n");
  const pageSize = 400;
  return (
    <aside className="git-drawer" aria-label="Git drawer">
      <div className="drawer-heading">
        <GitBranch />
        <h2>Source control</h2>
        <IconButton label="Refresh Git status" onClick={onRefresh}>
          <RefreshCw />
        </IconButton>
        <IconButton label="Close Git drawer" onClick={onClose}>
          <X />
        </IconButton>
      </div>
      {project && data?.repository && (
        <div className="git-summary">
          <div>
            <BranchTag branch={data.branch ?? "Detached HEAD"} />
            <span>{data.files.length} changed</span>
          </div>
          <Button size="sm" variant="outline" onClick={onCreate}>
            <GitFork /> Create worktree
          </Button>
        </div>
      )}
      <div className="git-scroll">
        {error && (
          <p className="inline-error" role="alert">
            {error}
          </p>
        )}
        {mutationError && (
          <p className="inline-error" role="alert">
            {mutationError}
          </p>
        )}
        {!error && !project && (
          <p className="sidebar-empty">Select a project to inspect Git changes.</p>
        )}
        {!error && project && !data && <p className="sidebar-empty">Reading Git status…</p>}
        {data && !data.repository && (
          <p className="sidebar-empty">This folder is not a Git repository.</p>
        )}
        {data?.repository && data.files.length === 0 && (
          <p className="sidebar-empty">Working tree is clean.</p>
        )}
        {groups
          .filter((group) => group.files.length > 0)
          .map((group) => (
            <section className="git-group" key={group.label}>
              <h3>
                {group.label}
                <span>{group.files.length}</span>
              </h3>
              {group.files.map((file) => (
                <div
                  className="git-file"
                  key={file.path}
                  data-selected={selection?.file === file.path && selection.staged === group.staged}
                >
                  <button
                    type="button"
                    title={file.path}
                    onClick={() => onSelect({ file: file.path, staged: group.staged })}
                  >
                    <FileCode2 />
                    <span>{file.path}</span>
                    <b>{group.staged ? file.index : file.worktree}</b>
                  </button>
                  <IconButton
                    label={(group.staged ? "Unstage " : "Stage ") + file.path}
                    onClick={() => stage(file.path, group.staged)}
                    disabled={pending !== null}
                  >
                    {group.staged ? <Minus /> : <Plus />}
                  </IconButton>
                </div>
              ))}
            </section>
          ))}
      </div>
      {selection && (
        <section className="git-diff" aria-label="File diff">
          <header>
            <FileCode2 />
            <strong title={selection.file}>{selection.file}</strong>
            <IconButton label="Close file diff" onClick={() => onSelect(null)}>
              <X />
            </IconButton>
          </header>
          {diffError ? (
            <p className="inline-error">{diffError}</p>
          ) : diff ? (
            <pre>
              {lines.slice(page * pageSize, (page + 1) * pageSize).map((line, index) => (
                <span
                  key={page * pageSize + index}
                  className={
                    line.startsWith("+")
                      ? "added"
                      : line.startsWith("-")
                        ? "removed"
                        : line.startsWith("@@")
                          ? "hunk"
                          : undefined
                  }
                >
                  {line + "\n"}
                </span>
              ))}
            </pre>
          ) : (
            <p className="sidebar-empty">Loading diff…</p>
          )}
          {lines.length > pageSize && (
            <div className="diff-pages">
              <Button variant="ghost" onClick={() => setPage(page - 1)} disabled={page === 0}>
                Previous
              </Button>
              <span>
                {page + 1} / {Math.ceil(lines.length / pageSize)}
              </span>
              <Button
                variant="ghost"
                onClick={() => setPage(page + 1)}
                disabled={(page + 1) * pageSize >= lines.length}
              >
                Next
              </Button>
            </div>
          )}
        </section>
      )}
    </aside>
  );
}
