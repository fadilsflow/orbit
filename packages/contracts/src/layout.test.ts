import { describe, expect, it } from "vite-plus/test";
import type { SplitPaneLeaf } from "./domain.ts";
import {
  activateTab,
  addTerminalTab,
  clampRatio,
  focusPane,
  movePane,
  movePaneToTab,
  renameTerminalTab,
  panes,
  removePane,
  removeTerminalSessions,
  reorderTerminalTab,
  terminalTabs,
  resizeSplit,
  splitPane,
} from "./layout.ts";

const leaf = (paneId: string): SplitPaneLeaf => ({
  type: "leaf",
  paneId,
  sessionId: "session-" + paneId,
});
const top = splitPane(leaf("a"), "a", leaf("b"), "horizontal", "outer");
const nested = splitPane(top, "b", leaf("c"), "vertical", "inner");

describe("recursive terminal workspace", () => {
  it("nests a split, collapses an orphan branch, and removes the final pane", () => {
    expect(panes(nested).map((pane) => pane.paneId)).toEqual(["a", "b", "c"]);
    expect(removePane(nested, "c")).toEqual(top);
    expect(removePane(leaf("a"), "a")).toBeNull();
  });

  it("swaps positions and moves a pane to an edge without duplicating sessions", () => {
    expect(panes(movePane(nested, "a", "c", "center", "swap")).map((pane) => pane.paneId)).toEqual([
      "c",
      "b",
      "a",
    ]);
    const moved = movePane(nested, "a", "b", "bottom", "drop");
    expect(panes(moved).map((pane) => pane.paneId)).toEqual(["b", "a", "c"]);
    expect(movePane(nested, "a", "a", "left", "no-op")).toBe(nested);
  });

  it("clamps, equalizes, and cycles focus in visual order", () => {
    expect(clampRatio(Number.NaN)).toBe(0.5);
    expect(resizeSplit(nested, "outer", 1)).toMatchObject({ ratio: 0.88 });
    expect(resizeSplit(nested, "inner", 0.01)).toMatchObject({ second: { ratio: 0.12 } });
    expect(resizeSplit(nested, "inner", 0.5)).toMatchObject({ second: { ratio: 0.5 } });
    expect(focusPane({ root: nested, focus: "c" }, 1)).toBe("a");
    expect(focusPane({ root: nested, focus: "a" }, -1)).toBe("c");
  });
});

describe("terminal tabs", () => {
  it("keeps legacy splits as the first tab and restores their focus when switching back", () => {
    const before = { root: nested, focus: "b" };
    const opened = addTerminalTab(before, "second-tab", leaf("d"));
    expect(terminalTabs(opened).map((tab) => [tab.id, tab.focus])).toEqual([
      ["initial", "b"],
      ["second-tab", "d"],
    ]);
    const restored = activateTab(opened, "initial");
    expect(restored.root).toEqual(nested);
    expect(restored.focus).toBe("b");
    expect(reorderTerminalTab(restored, "second-tab", "initial", false)).toMatchObject({
      tabs: { activeId: "initial", activeIndex: 1 },
    });
  });

  it("removes sessions in parked tabs and switches to a surviving tab when the active one closes", () => {
    const opened = addTerminalTab({ root: nested, focus: "b" }, "second-tab", leaf("d"));
    const remaining = removeTerminalSessions(opened, new Set(["session-b", "session-d"]));
    expect(remaining.tabs?.activeId).toBe("initial");
    expect(panes(remaining.root).map((pane) => pane.paneId)).toEqual(["a", "c"]);
    expect(remaining.focus).toBe("a");
  });
  it("moves a live pane to another tab or detaches it without changing its identity", () => {
    const original = addTerminalTab(
      { root: nested, focus: "b" },
      "destination",
      leaf("d"),
      "Scratch",
    );
    const moved = movePaneToTab(
      original,
      "b",
      "destination",
      "unused",
      "Build",
      "horizontal",
      "merged",
    );
    expect(panes(moved.root)).toEqual([leaf("d"), leaf("b")]);
    expect(moved).toMatchObject({ focus: "b", tabs: { activeTitle: "Scratch" } });
    const detached = movePaneToTab(moved, "b", null, "detached", "Build", "horizontal", "unused");
    expect(terminalTabs(detached).map((tab) => panes(tab.root).map((pane) => pane.paneId))).toEqual(
      [["a", "c"], ["d"], ["b"]],
    );
    expect(renameTerminalTab(detached, "detached", "Build log").tabs?.activeTitle).toBe(
      "Build log",
    );
  });
});
