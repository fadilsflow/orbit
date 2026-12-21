import { ArrowLeft, ArrowRight, FolderGit2, ListTodo } from "lucide-react";
import type { ReactNode } from "react";
import { IconButton } from "./chrome.tsx";
import { WorkspaceIcon } from "./workspace-icons.tsx";

export type WorkspaceSurface = "terminal" | "control" | "projects" | "tasks";

type HistoryButton = { enabled: boolean; run: () => void; shortcut: string };

export function WorkspaceSidebar({
  onToggle,
  back,
  forward,
  onPalette,
  onSurface,
  surface,
  settings,
  children,
}: {
  onToggle: () => void;
  back: HistoryButton;
  forward: HistoryButton;
  onPalette: () => void;
  onSurface: (surface: WorkspaceSurface) => void;
  surface: WorkspaceSurface;
  settings: boolean;
  children: ReactNode;
}) {
  return (
    <aside className="workspace-sidebar" id="workspace-sidebar" aria-label="Workspace sidebar">
      <div className="sidebar-brand">
        <strong>Orbit</strong>
        <IconButton label="Toggle projects sidebar" onClick={onToggle}>
          <WorkspaceIcon name="panel" />
        </IconButton>
        <div className="workspace-history-controls" role="group" aria-label="Workspace history">
          <IconButton
            label="Go back"
            title={`Go back (${back.shortcut})`}
            disabled={!back.enabled}
            onClick={back.run}
          >
            <ArrowLeft />
          </IconButton>
          <IconButton
            label="Go forward"
            title={`Go forward (${forward.shortcut})`}
            disabled={!forward.enabled}
            onClick={forward.run}
          >
            <ArrowRight />
          </IconButton>
        </div>
      </div>
      {!settings && (
        <>
          <div className="sidebar-command-search">
            <button type="button" aria-label="Open command palette" onClick={onPalette}>
              <WorkspaceIcon name="search" />
              <span>Search</span>
            </button>
          </div>
          <nav aria-label="Workspace surfaces" className="sidebar-navigation">
            <button
              type="button"
              aria-current={surface === "control" ? "page" : undefined}
              onClick={() => onSurface("control")}
            >
              <WorkspaceIcon name="portfolio" /> Control Center
            </button>
            <button
              type="button"
              aria-current={surface === "projects" ? "page" : undefined}
              onClick={() => onSurface("projects")}
            >
              <FolderGit2 /> Projects
            </button>
            <button
              type="button"
              aria-current={surface === "tasks" ? "page" : undefined}
              onClick={() => onSurface("tasks")}
            >
              <ListTodo /> Tasks
            </button>
            <button
              type="button"
              aria-current={surface === "terminal" ? "page" : undefined}
              onClick={() => onSurface("terminal")}
            >
              <WorkspaceIcon name="terminal" /> Terminal
            </button>
          </nav>
        </>
      )}
      {children}
    </aside>
  );
}
