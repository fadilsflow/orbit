import { constants } from "node:fs";
import { execFile } from "node:child_process";
import { realpath, stat, mkdir, open, lstat } from "node:fs/promises";
import { basename, isAbsolute, join, relative, resolve, sep } from "node:path";
import { promisify } from "node:util";
import type { GitStatus, LocalProject, Worktree } from "@orbit/contracts/ade";
import { AdeFailure } from "./failure.ts";

const execute = promisify(execFile);
const error = (message: string, status = 400) => new AdeFailure({ message, status });
const gitEnv = Object.fromEntries(
  Object.entries(process.env).filter(([key]) => !key.startsWith("GIT_")),
);

async function git(cwd: string, args: string[]) {
  try {
    return (
      await execute(
        "git",
        [
          "-c",
          "core.hooksPath=/dev/null",
          "-c",
          "core.fsmonitor=false",
          "--literal-pathspecs",
          ...args,
        ],
        {
          cwd,
          env: { ...gitEnv, GIT_TERMINAL_PROMPT: "0", GIT_OPTIONAL_LOCKS: "0", LC_ALL: "C" },
          timeout: 8000,
          maxBuffer: 1024 * 1024,
          windowsHide: true,
        },
      )
    ).stdout;
  } catch (cause) {
    const detail = cause as { stderr?: string; killed?: boolean; code?: string };
    if (detail.code === "ENOENT") throw error("Git is unavailable on PATH", 503);
    if (detail.killed) throw error("Git operation timed out", 504);
    if (detail.code === "ERR_CHILD_PROCESS_STDIO_MAXBUFFER")
      throw error("Git output exceeded 1 MiB", 413);
    const message = detail.stderr?.trim();
    throw error(message || "Git operation failed");
  }
}

export async function canonicalDirectory(path: string) {
  if (!isAbsolute(path) || path.includes("\0")) throw error("Enter an absolute folder path");
  try {
    const canonical = await realpath(path);
    if (!(await stat(canonical)).isDirectory()) throw error("Path is not a folder");
    return canonical;
  } catch (cause) {
    if (cause instanceof AdeFailure) throw cause;
    throw error("Folder does not exist or cannot be accessed", 404);
  }
}

async function repoAt(cwd: string) {
  try {
    const top = (await git(cwd, ["rev-parse", "--show-toplevel"])).trimEnd();
    return (await realpath(top)) === cwd;
  } catch (cause) {
    if (cause instanceof AdeFailure && /not a git repository/i.test(cause.message)) return false;
    throw cause;
  }
}

export async function worktrees(root: string): Promise<ReadonlyArray<Worktree>> {
  if (!(await repoAt(root))) return [];
  const entries = (await git(root, ["worktree", "list", "--porcelain", "-z"])).split("\0\0");
  return entries.flatMap((entry, index) => {
    const fields = entry.split("\0");
    const name = fields.find((field) => field.startsWith("worktree "))?.slice(9);
    if (!name || fields.includes("bare") || fields.some((field) => field.startsWith("prunable")))
      return [];
    return [
      {
        path: name,
        branch: fields.find((field) => field.startsWith("branch refs/heads/"))?.slice(18) ?? null,
        primary: index === 0,
        detached: fields.includes("detached"),
        locked: fields.some((field) => field === "locked" || field.startsWith("locked ")),
      },
    ];
  });
}

export async function projectDirectory(project: LocalProject, requested?: string | null) {
  const root = await canonicalDirectory(project.repoPath);
  if (root !== project.repoPath) throw error("Registered project folder changed on disk", 403);
  if (requested == null || requested === root) return root;
  if (!isAbsolute(requested) || resolve(requested) !== requested)
    throw error("Invalid worktree path", 403);
  if (!(await worktrees(root)).some((tree) => tree.path === requested))
    throw error("Path is outside the registered project worktrees", 403);
  const cwd = await canonicalDirectory(requested);
  if (cwd !== requested || !(await repoAt(cwd)))
    throw error("Worktree folder changed on disk", 403);
  const common = (path: string) =>
    git(path, ["rev-parse", "--path-format=absolute", "--git-common-dir"]).then((raw) =>
      realpath(raw.trimEnd()),
    );
  if ((await common(root)) !== (await common(cwd)))
    throw error("Worktree belongs to another repository", 403);
  return cwd;
}

const isInside = (root: string, file: string) => {
  const entry = relative(root, file);
  return entry !== "" && entry !== ".." && !entry.startsWith(".." + sep) && !isAbsolute(entry);
};

export async function scopedTerminalDirectory(root: string, requested: string) {
  const cwd = await canonicalDirectory(requested);
  if (cwd !== requested || (cwd !== root && !isInside(root, cwd)))
    throw error("Working directory is outside the registered checkout", 403);
  return cwd;
}

function safeFile(cwd: string, file: string) {
  if (
    !file ||
    file.includes("\0") ||
    isAbsolute(file) ||
    file
      .split(/[\\/]/)
      .some((part) => part === ".." || part === "." || part.toLowerCase() === ".git") ||
    !isInside(cwd, resolve(cwd, file))
  ) {
    throw error("Invalid repository file path", 403);
  }
  return file;
}

async function statusFiles(cwd: string) {
  const fields = (
    await git(cwd, [
      "status",
      "--porcelain=v1",
      "-z",
      "--untracked-files=all",
      "--no-renames",
      "--ignore-submodules=all",
    ])
  ).split("\0");
  return fields
    .filter((field) => field.length >= 4)
    .map((field) => ({
      path: field.slice(3),
      index: field.slice(0, 1),
      worktree: field.slice(1, 2),
    }));
}

export async function checkoutBranch(cwd: string) {
  try {
    return (await repoAt(cwd))
      ? (await git(cwd, ["branch", "--show-current"])).trim() || null
      : null;
  } catch (cause) {
    if (cause instanceof AdeFailure && cause.status === 503) return null;
    throw cause;
  }
}

export async function gitStatus(project: LocalProject, target?: string): Promise<GitStatus> {
  const cwd = await projectDirectory(project, target);
  if (!(await repoAt(cwd))) return { repository: false, branch: null, files: [], worktrees: [] };
  const [branch, files, trees] = await Promise.all([
    git(cwd, ["branch", "--show-current"]),
    statusFiles(cwd),
    worktrees(project.repoPath),
  ]);
  return { repository: true, branch: branch.trim() || null, files, worktrees: trees };
}

export async function createWorktree(
  project: LocalProject,
  baseDir: string,
  name: string,
  base?: string,
) {
  if (!/^[a-zA-Z0-9][a-zA-Z0-9_-]{0,63}$/.test(name))
    throw error("Use letters, numbers, hyphens, or underscores for the worktree name");
  const cwd = await projectDirectory(project);
  if (!(await repoAt(cwd))) throw error("The project folder is not a Git repository");
  const branch = "orbit/" + name;
  const commit = (
    await git(cwd, [
      "rev-parse",
      "--verify",
      "--end-of-options",
      (base?.trim() || "HEAD") + "^{commit}",
    ])
  ).trim();
  if (!/^[a-f0-9]{40,64}$/.test(commit)) throw error("Base ref did not resolve to a commit");
  await mkdir(baseDir, { recursive: true, mode: 0o700 });
  if ((await realpath(baseDir)) !== baseDir) throw error("Worktree storage path changed", 403);
  const path = join(baseDir, project.id + "-" + name);
  if (
    !isInside(baseDir, path) ||
    (await lstat(path).then(
      () => true,
      (cause: NodeJS.ErrnoException) => {
        if (cause.code === "ENOENT") return false;
        throw cause;
      },
    ))
  )
    throw error("Worktree destination already exists or is invalid", 409);
  await git(cwd, ["worktree", "add", "-b", branch, "--", path, commit]);
  return { path, branch, primary: false, detached: false, locked: false } satisfies Worktree;
}

export async function removeWorktree(project: LocalProject, path: string, force: boolean) {
  await projectDirectory(project, path);
  const tree = (await worktrees(project.repoPath)).find((item) => item.path === path);
  if (!tree || tree.primary || tree.locked || tree.path === project.repoPath)
    throw error("The primary, locked, or unregistered worktree cannot be removed", 403);
  if (!force && (await statusFiles(path)).length)
    throw error("Worktree has local changes. Confirm force removal to discard them.", 409);
  await git(project.repoPath, ["worktree", "remove", ...(force ? ["--force"] : []), "--", path]);
}

export async function gitDiff(
  project: LocalProject,
  target: string | undefined,
  file: string,
  staged: boolean,
) {
  const cwd = await projectDirectory(project, target);
  if (!(await repoAt(cwd))) throw error("The project folder is not a Git repository");
  safeFile(cwd, file);
  const entry = (await statusFiles(cwd)).find((item) => item.path === file);
  if (!entry) throw error("File has no current changes", 404);
  if (!staged && entry.index === "?") {
    const path = join(cwd, file);
    const metadata = await lstat(path);
    if (!metadata.isFile() || (await realpath(path)) !== path)
      return "Untracked link or special file";
    if (metadata.size > 256 * 1024) throw error("Preview is limited to 256 KiB", 413);
    const handle = await open(
      path,
      constants.O_RDONLY | (constants.O_NOFOLLOW ?? 0) | (constants.O_NONBLOCK ?? 0),
    );
    const buffer = await handle
      .read(Buffer.alloc(256 * 1024 + 1), 0, 256 * 1024 + 1, 0)
      .then(({ buffer, bytesRead }) => buffer.subarray(0, bytesRead))
      .finally(() => handle.close());
    if (buffer.length > 256 * 1024) throw error("Preview is limited to 256 KiB", 413);
    if (buffer.includes(0)) return "Binary file";
    return (
      "+++ " +
      basename(file) +
      "\n" +
      buffer
        .toString("utf8")
        .split("\n")
        .map((line) => "+" + line)
        .join("\n")
    );
  }
  return git(cwd, [
    "diff",
    "--no-ext-diff",
    "--no-textconv",
    "--no-color",
    ...(staged ? ["--cached"] : []),
    "--",
    file,
  ]);
}

export async function stageFile(
  project: LocalProject,
  target: string | undefined,
  file: string,
  staged: boolean,
) {
  const cwd = await projectDirectory(project, target);
  if (!(await repoAt(cwd))) throw error("The project folder is not a Git repository");
  safeFile(cwd, file);
  if (!(await statusFiles(cwd)).some((entry) => entry.path === file))
    throw error("File has no current changes", 404);
  if (!staged) await git(cwd, ["add", "--", file]);
  else {
    const hasHead = await git(cwd, ["rev-parse", "--verify", "--quiet", "HEAD"]).then(
      () => true,
      (cause: unknown) => {
        if (cause instanceof AdeFailure && cause.message === "Git operation failed") return false;
        throw cause;
      },
    );
    await git(cwd, hasHead ? ["restore", "--staged", "--", file] : ["rm", "--cached", "--", file]);
  }
}
