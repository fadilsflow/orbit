import { expect, it } from "vite-plus/test";
import { emptyHistory, historyDestination, visitWorkspace } from "./workspace-history.ts";

it("walks visited checkouts, skips removed worktrees, and truncates forward history on a new visit", () => {
  const root = { projectId: "project", path: null };
  const first = { projectId: "project", path: "/work/first" };
  const second = { projectId: "project", path: "/work/second" };
  const other = { projectId: "other", path: null };
  const opened = visitWorkspace(visitWorkspace(emptyHistory, root, first), first, second);
  expect(visitWorkspace(opened, second, second)).toBe(opened);
  expect(historyDestination(opened, -1, (entry) => entry !== first)).toEqual({
    index: 0,
    entry: root,
  });
  const back = { ...opened, cursor: 1 };
  expect(historyDestination(back, 1, () => true)).toEqual({ index: 2, entry: second });
  const branched = visitWorkspace(back, first, other);
  expect(branched.entries).toEqual([root, first, other]);
  expect(historyDestination(branched, 1, () => true)).toBeNull();
});
