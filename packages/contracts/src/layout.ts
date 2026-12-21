import type { Layout, TerminalTab } from "./ade.ts";
import type { SplitDirection, SplitLayoutNode, SplitPaneLeaf } from "./domain.ts";

export const clampRatio = (ratio: number) =>
  Number.isFinite(ratio) ? Math.min(0.88, Math.max(0.12, ratio)) : 0.5;

export function panes(root: SplitLayoutNode | null): ReadonlyArray<SplitPaneLeaf> {
  if (!root) return [];
  return root.type === "leaf" ? [root] : [...panes(root.first), ...panes(root.second)];
}

function mapPane(
  root: SplitLayoutNode,
  id: string,
  change: (pane: SplitPaneLeaf) => SplitLayoutNode,
): SplitLayoutNode {
  if (root.type === "leaf") return root.paneId === id ? change(root) : root;
  return {
    ...root,
    first: mapPane(root.first, id, change),
    second: mapPane(root.second, id, change),
  };
}

export function splitPane(
  root: SplitLayoutNode | null,
  target: string | null,
  leaf: SplitPaneLeaf,
  direction: SplitDirection,
  splitId: string,
  before = false,
): SplitLayoutNode {
  if (!root) return leaf;
  const id = panes(root).find((pane) => pane.paneId === target)?.paneId ?? panes(root)[0]?.paneId;
  return id
    ? mapPane(root, id, (pane) => ({
        type: "split",
        splitId,
        direction,
        ratio: 0.5,
        first: before ? leaf : pane,
        second: before ? pane : leaf,
      }))
    : leaf;
}

export function removePane(root: SplitLayoutNode | null, id: string): SplitLayoutNode | null {
  if (!root) return null;
  if (root.type === "leaf") return root.paneId === id ? null : root;
  const first = removePane(root.first, id);
  const second = removePane(root.second, id);
  return first && second ? { ...root, first, second } : (first ?? second);
}

export function resizeSplit(
  root: SplitLayoutNode | null,
  id: string,
  ratio: number,
): SplitLayoutNode | null {
  if (!root || root.type === "leaf") return root;
  if (root.splitId === id) return { ...root, ratio: clampRatio(ratio) };
  return {
    ...root,
    first: resizeSplit(root.first, id, ratio) ?? root.first,
    second: resizeSplit(root.second, id, ratio) ?? root.second,
  };
}

export type PaneDrop = "center" | "left" | "right" | "top" | "bottom";
export function movePane(
  root: SplitLayoutNode | null,
  from: string,
  to: string,
  zone: PaneDrop,
  splitId: string,
): SplitLayoutNode | null {
  if (!root || from === to) return root;
  const leaves = panes(root);
  const source = leaves.find((pane) => pane.paneId === from);
  const target = leaves.find((pane) => pane.paneId === to);
  if (!source || !target) return root;
  if (zone === "center") {
    // Replace by position in one pass so swapped identifiers remain unique.
    const swap = (node: SplitLayoutNode): SplitLayoutNode =>
      node.type === "split"
        ? { ...node, first: swap(node.first), second: swap(node.second) }
        : node.paneId === from
          ? target
          : node.paneId === to
            ? source
            : node;
    return swap(root);
  }
  return splitPane(
    removePane(root, from),
    to,
    source,
    zone === "left" || zone === "right" ? "horizontal" : "vertical",
    splitId,
    zone === "left" || zone === "top",
  );
}

export function focusPane(layout: Layout, step: 1 | -1): string | null {
  const leaves = panes(layout.root);
  if (!leaves.length) return null;
  const index = leaves.findIndex((pane) => pane.paneId === layout.focus);
  return (
    leaves[
      index < 0
        ? step === 1
          ? 0
          : leaves.length - 1
        : (index + step + leaves.length) % leaves.length
    ]?.paneId ?? null
  );
}

/** Older projects have one tab, stored directly as root and focus. */
export function terminalTabs(layout: Layout): ReadonlyArray<TerminalTab> {
  if (!layout.root) return [];
  const active = {
    id: layout.tabs?.activeId ?? "initial",
    root: layout.root,
    focus: layout.focus,
    ...(layout.tabs?.activeTitle !== undefined ? { title: layout.tabs.activeTitle } : {}),
    ...(layout.tabs?.activeCustomTitle ? { customTitle: true as const } : {}),
  };
  if (!layout.tabs) return [active];
  const { activeIndex, parked } = layout.tabs;
  return [...parked.slice(0, activeIndex), active, ...parked.slice(activeIndex)];
}

export function composeTabs(
  tabs: ReadonlyArray<TerminalTab>,
  activeId: string | undefined,
): Layout {
  const index = Math.max(
    0,
    tabs.findIndex((tab) => tab.id === activeId),
  );
  const active = tabs[index];
  if (!active) return { root: null, focus: null };
  return {
    root: active.root,
    focus: active.focus,
    tabs: {
      activeId: active.id,
      ...(active.title !== undefined ? { activeTitle: active.title } : {}),
      ...(active.customTitle ? { activeCustomTitle: true as const } : {}),
      activeIndex: index,
      parked: tabs.filter((tab) => tab.id !== active.id),
    },
  };
}

export function activateTab(layout: Layout, id: string): Layout {
  const tabs = terminalTabs(layout);
  if (id === (layout.tabs?.activeId ?? "initial") || !tabs.some((tab) => tab.id === id))
    return layout;
  return composeTabs(tabs, id);
}

export function addTerminalTab(
  layout: Layout,
  id: string,
  leaf: SplitPaneLeaf,
  title?: string,
): Layout {
  return composeTabs(
    [
      ...terminalTabs(layout),
      { id, root: leaf, focus: leaf.paneId, ...(title === undefined ? {} : { title }) },
    ],
    id,
  );
}

export function reorderTerminalTab(
  layout: Layout,
  id: string,
  target: string,
  after: boolean,
): Layout {
  if (id === target) return layout;
  const tabs = terminalTabs(layout);
  const source = tabs.find((tab) => tab.id === id);
  const remaining = tabs.filter((tab) => tab.id !== id);
  const index = remaining.findIndex((tab) => tab.id === target);
  if (!source || index < 0) return layout;
  remaining.splice(index + (after ? 1 : 0), 0, source);
  return composeTabs(remaining, layout.tabs?.activeId ?? "initial");
}

export function removeTerminalSessions(layout: Layout, ids: ReadonlySet<string>): Layout {
  const tabs = terminalTabs(layout);
  const active = layout.tabs?.activeId ?? "initial";
  let changed = false;
  const remaining = tabs.flatMap((tab) => {
    let root: SplitLayoutNode | null = tab.root;
    for (const pane of panes(tab.root)) {
      if (!ids.has(pane.sessionId)) continue;
      root = removePane(root, pane.paneId);
      changed = true;
    }
    if (!root) return [];
    const focus = panes(root).some((pane) => pane.paneId === tab.focus)
      ? tab.focus
      : focusPane({ root, focus: null }, 1);
    return [{ ...tab, root, focus }];
  });
  if (!changed) return layout;
  const activeIndex = tabs.findIndex((tab) => tab.id === active);
  const neighbor = remaining[Math.max(0, Math.min(activeIndex, remaining.length - 1))];
  return composeTabs(remaining, remaining.some((tab) => tab.id === active) ? active : neighbor?.id);
}

export function equalizeSplits(root: SplitLayoutNode | null): SplitLayoutNode | null {
  if (!root || root.type === "leaf") return root;
  return {
    ...root,
    ratio: 0.5,
    first: equalizeSplits(root.first) ?? root.first,
    second: equalizeSplits(root.second) ?? root.second,
  };
}

export function renameTerminalTab(layout: Layout, id: string, title: string): Layout {
  const tabs = terminalTabs(layout);
  if (!tabs.some((tab) => tab.id === id)) return layout;
  return composeTabs(
    tabs.map((tab) => (tab.id === id ? { ...tab, title, customTitle: true } : tab)),
    layout.tabs?.activeId ?? "initial",
  );
}

/** Move a live pane between tabs without changing its pane ID or PTY session. */
export function movePaneToTab(
  layout: Layout,
  paneId: string,
  destination: string | null,
  newId: string,
  title: string,
  direction: SplitDirection,
  splitId: string,
): Layout {
  const tabs = terminalTabs(layout);
  const sourceTab = tabs.find((tab) => panes(tab.root).some((pane) => pane.paneId === paneId));
  const pane = sourceTab && panes(sourceTab.root).find((pane) => pane.paneId === paneId);
  if (!sourceTab || !pane || sourceTab.id === destination) return layout;
  if (destination && !tabs.some((tab) => tab.id === destination)) return layout;
  if (!destination && sourceTab.root.type === "leaf") return layout;
  const detached = removeTerminalSessions(layout, new Set([pane.sessionId]));
  if (!destination) return addTerminalTab(detached, newId, pane, title);
  const moved = terminalTabs(detached).map((tab) =>
    tab.id === destination
      ? {
          ...tab,
          root: splitPane(tab.root, tab.focus, pane, direction, splitId),
          focus: pane.paneId,
        }
      : tab,
  );
  return composeTabs(moved, destination);
}
