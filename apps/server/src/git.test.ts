import { execFileSync } from "node:child_process";
import { mkdir, mkdtemp, realpath, rm, symlink, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, it } from "vite-plus/test";
import {
  createWorktree,
  gitDiff,
  gitStatus,
  projectDirectory,
  removeWorktree,
  stageFile,
  scopedTerminalDirectory,
} from "./git.ts";

it("scopes Git to the registered checkout and validates linked worktrees", async () => {
  const fixture = await realpath(await mkdtemp(join(tmpdir(), "orbit-git-")));
  try {
    const repo = join(fixture, "repo");
    execFileSync("git", ["init", "-q", "-b", "main", repo]);
    const git = (...args: string[]) =>
      execFileSync("git", [
        "-C",
        repo,
        "-c",
        "user.name=Orbit",
        "-c",
        "user.email=orbit@example.invalid",
        ...args,
      ]);
    git("commit", "--allow-empty", "-m", "initial");
    const project = {
      id: "project",
      name: "Repo",
      repoPath: repo,
      createdAt: "",
      pinned: false,
      archived: false,
      position: 0,
    };
    expect(await gitStatus(project)).toMatchObject({ repository: true, branch: "main", files: [] });

    await writeFile(join(repo, "main.txt"), "local change\n");
    expect(await gitStatus(project)).toMatchObject({
      files: [{ path: "main.txt", index: "?", worktree: "?" }],
    });
    expect(await gitDiff(project, undefined, "main.txt", false)).toContain("+local change");
    await stageFile(project, undefined, "main.txt", false);
    expect(await gitDiff(project, undefined, "main.txt", true)).toContain("+local change");
    await stageFile(project, undefined, "main.txt", true);

    const nested = join(repo, "src");
    await mkdir(nested);
    expect(await scopedTerminalDirectory(repo, nested)).toBe(nested);
    await symlink(fixture, join(repo, "outside"), "dir");
    await expect(scopedTerminalDirectory(repo, join(repo, "outside"))).rejects.toMatchObject({
      status: 403,
    });
    await expect(projectDirectory(project, fixture)).rejects.toMatchObject({ status: 403 });
    await expect(projectDirectory(project, repo + "/../repo")).rejects.toMatchObject({
      status: 403,
    });
    await expect(gitDiff(project, undefined, "../secret", false)).rejects.toMatchObject({
      status: 403,
    });
    await expect(
      createWorktree(project, join(fixture, "trees"), "../escape"),
    ).rejects.toMatchObject({ status: 400 });
    const tree = await createWorktree(project, join(fixture, "trees"), "review", "main");
    expect(tree.branch).toBe("orbit/review");
    expect(await projectDirectory(project, tree.path)).toBe(tree.path);
    expect((await gitStatus(project, tree.path)).worktrees).toContainEqual(tree);

    const alias = join(fixture, "alias");
    await symlink(tree.path, alias, "dir");
    await expect(projectDirectory(project, alias)).rejects.toMatchObject({ status: 403 });
    await expect(removeWorktree(project, repo, true)).rejects.toMatchObject({ status: 403 });
    await writeFile(join(tree.path, "untouched"), "dirty");
    await expect(removeWorktree(project, tree.path, false)).rejects.toMatchObject({ status: 409 });
    await rm(join(tree.path, "untouched"));
    await removeWorktree(project, tree.path, false);
    expect((await gitStatus(project)).worktrees).toHaveLength(1);
  } finally {
    await rm(fixture, { recursive: true, force: true });
  }
});
