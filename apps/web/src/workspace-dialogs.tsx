import {
  presets,
  type AdeState,
  type LocalProject,
  type LocalSession,
  type ProjectAppearance,
  type QuickCommand,
  type Worktree,
} from "@orbit/contracts/ade";
import type { SplitDirection, TerminalPreset, TerminalResume } from "@orbit/contracts/domain";
import { Button } from "@orbit/ui/button";
import { FolderOpen } from "lucide-react";
import { useState } from "react";
import { ProjectAppearanceField, projectInitials } from "./project-appearance.tsx";
import { Field, FormModal, formText, presetName } from "./chrome.tsx";

export type ZoomStep = -1 | 0 | 1;

export type LaunchRequest = {
  project: LocalProject;
  path: string | null;
  preset: TerminalPreset;
  title?: string;
  command?: string;
  target?: string | null;
  direction?: SplitDirection;
  inheritFromSessionId?: string;
  resume?: TerminalResume;
};
export type Overlay =
  | { type: "project"; project?: LocalProject }
  | { type: "launch"; request: LaunchRequest; trees: ReadonlyArray<Worktree> }
  | { type: "worktree"; project: LocalProject }
  | { type: "resume"; request: LaunchRequest & { preset: "codex" | "antigravity" } }
  | { type: "session"; session: LocalSession }
  | { type: "quick"; command?: QuickCommand }
  | { type: "run"; command: QuickCommand }
  | {
      type: "confirm";
      title: string;
      description: string;
      label: string;
      focusSubmit?: boolean;
      run: () => Promise<unknown>;
    };

declare global {
  interface Window {
    orbitDesktop?: {
      platform?: string;
      chooseFolder: () => Promise<string | null>;
      pasteTerminal?: () => Promise<void>;
      copyTerminal?: (text: string) => Promise<void>;
      getZoomFactor?: () => number;
      setZoomFactor?: (factor: number) => void;
      onZoomShortcut?: (callback: (step: ZoomStep) => void) => () => void;
      syncWindowChrome?: () => Promise<{ fullscreen: boolean; zoomFactor: number }>;
      isFullscreen?: () => Promise<boolean>;
      onFullscreenChange?: (callback: (fullscreen: boolean) => void) => () => void;
      onZoomChange?: (callback: (zoomFactor: number) => void) => () => void;
      onOpenSettings?: (callback: () => void) => () => void;
    };
  }
}

type Handlers = {
  state: AdeState | null;
  activeProject?: LocalProject;
  onProject: (
    name: string,
    path: string,
    previous?: LocalProject,
    appearance?: ProjectAppearance,
  ) => Promise<void>;
  onLaunch: (input: LaunchRequest) => Promise<void>;
  onWorktree: (project: LocalProject, name: string, base: string) => Promise<void>;
  onSession: (session: LocalSession, data: FormData) => Promise<void>;
  onQuick: (name: string, command: string, scope: string | null, id?: string) => Promise<void>;
  onRun: (command: QuickCommand, split: boolean) => Promise<void>;
  onClose: () => void;
};

function ProjectDialog({
  previous,
  onProject,
  onClose,
}: Pick<Handlers, "onProject" | "onClose"> & { previous?: LocalProject }) {
  const [path, setPath] = useState(previous?.repoPath ?? "");
  const [pickerError, setPickerError] = useState("");
  const [appearance, setAppearance] = useState(previous?.appearance);
  const [label, setLabel] = useState(previous?.name ?? "");
  return (
    <FormModal
      title={previous ? "Edit project" : "Add project"}
      submitLabel={previous ? "Save changes" : "Add project"}
      onClose={onClose}
      onSubmit={(data) =>
        onProject(formText(data, "name"), path, previous, previous ? appearance : undefined)
      }
    >
      {!previous && (
        <Field label="Folder path" hint="Use an absolute path on this machine.">
          <div className="folder-field">
            <input
              name="path"
              autoFocus
              value={path}
              onChange={(event) => setPath(event.target.value)}
              required
              placeholder="/path/to/project"
            />
            {window.orbitDesktop && (
              <Button
                variant="outline"
                type="button"
                onClick={() => {
                  void window.orbitDesktop?.chooseFolder().then(
                    (value) => {
                      if (value) setPath(value);
                    },
                    (cause: unknown) => setPickerError(String(cause)),
                  );
                }}
              >
                <FolderOpen /> Browse
              </Button>
            )}
          </div>
        </Field>
      )}
      {previous && <code className="path-output">{previous.repoPath}</code>}
      {pickerError && <p className="inline-error">{pickerError}</p>}
      <Field label={previous ? "Project label" : "Project name (optional)"}>
        <input
          name="name"
          autoFocus={Boolean(previous)}
          value={label}
          onChange={(event) => setLabel(event.target.value)}
          required={Boolean(previous)}
          maxLength={100}
          placeholder="Use folder name"
        />
      </Field>
      {previous && (
        <ProjectAppearanceField
          value={appearance ?? { kind: "letters", value: projectInitials(label) }}
          onChange={setAppearance}
          project={{ ...previous, name: label }}
        />
      )}
    </FormModal>
  );
}

function LaunchDialog({
  request,
  trees,
  onLaunch,
  onClose,
}: Pick<Handlers, "onLaunch" | "onClose"> & {
  request: LaunchRequest;
  trees: ReadonlyArray<Worktree>;
}) {
  const [preset, setPreset] = useState(request.preset);
  return (
    <FormModal
      title="New terminal session"
      submitLabel="Launch terminal"
      onClose={onClose}
      onSubmit={(data) =>
        onLaunch({
          ...request,
          path: formText(data, "path") || null,
          title: formText(data, "title"),
          preset,
          command: formText(data, "command"),
        })
      }
    >
      <Field label="Launch preset">
        <select
          name="preset"
          value={preset}
          onChange={(event) => setPreset(event.target.value as TerminalPreset)}
        >
          {presets.map((value) => (
            <option key={value} value={value}>
              {presetName[value]}
            </option>
          ))}
        </select>
      </Field>
      <Field label="Working directory">
        <select name="path" defaultValue={request.path ?? ""}>
          <option value="">{request.project.name} · project folder</option>
          {trees
            .filter((tree) => tree.path !== request.project.repoPath)
            .map((tree) => (
              <option key={tree.path} value={tree.path}>
                {tree.branch ?? tree.path}
              </option>
            ))}
          {request.path && !trees.some((tree) => tree.path === request.path) && (
            <option value={request.path}>{request.path}</option>
          )}
        </select>
      </Field>
      <Field label="Session name (optional)">
        <input
          name="title"
          defaultValue={request.title}
          placeholder={presetName[preset]}
          maxLength={100}
        />
      </Field>
      {preset === "custom" && (
        <Field label="Command" hint="Leave empty to use the configured custom executable.">
          <textarea
            name="command"
            autoFocus
            rows={3}
            defaultValue={request.command}
            placeholder="pnpm dev"
          />
        </Field>
      )}
    </FormModal>
  );
}

export function WorkspaceDialog({ overlay, handlers }: { overlay: Overlay; handlers: Handlers }) {
  const { onClose } = handlers;
  switch (overlay.type) {
    case "project":
      return (
        <ProjectDialog
          {...(overlay.project ? { previous: overlay.project } : {})}
          onClose={onClose}
          onProject={handlers.onProject}
        />
      );
    case "launch":
      return (
        <LaunchDialog
          request={overlay.request}
          trees={overlay.trees}
          onClose={onClose}
          onLaunch={handlers.onLaunch}
        />
      );
    case "resume": {
      const { request } = overlay;
      return (
        <FormModal
          title={`Resume ${presetName[request.preset]}`}
          submitLabel="Open in terminal"
          onClose={handlers.onClose}
          onSubmit={(data) =>
            handlers.onLaunch({
              ...request,
              resume: { id: formText(data, "conversation") || null },
            })
          }
        >
          <Field
            label={request.preset === "codex" ? "Conversation ID (optional)" : "Conversation ID"}
            hint={
              request.preset === "codex"
                ? "Leave empty to open the Codex picker for this working directory."
                : "Find the ID in Antigravity with agy conversations list."
            }
          >
            <input
              name="conversation"
              defaultValue={request.resume?.id ?? ""}
              autoFocus
              maxLength={36}
              required={request.preset === "antigravity"}
              spellCheck={false}
              autoCapitalize="off"
            />
          </Field>
        </FormModal>
      );
    }
    case "worktree":
      return (
        <FormModal
          title="Create worktree"
          description={`Create an isolated checkout for ${overlay.project.name}.`}
          submitLabel="Create worktree"
          onClose={onClose}
          onSubmit={(data) =>
            handlers.onWorktree(overlay.project, formText(data, "name"), formText(data, "base"))
          }
        >
          <Field label="Worktree name" hint="Orbit creates a branch named orbit/<name>.">
            <input
              name="name"
              autoFocus
              required
              maxLength={64}
              pattern="[a-zA-Z0-9][a-zA-Z0-9_\-]*"
              placeholder="feature-name"
            />
          </Field>
          <Field label="Base ref (optional)" hint="Defaults to the project folder’s HEAD.">
            <input name="base" placeholder="HEAD" />
          </Field>
        </FormModal>
      );
    case "session":
      return (
        <FormModal
          title="Session details"
          submitLabel="Save details"
          onClose={onClose}
          onSubmit={(data) => handlers.onSession(overlay.session, data)}
        >
          <Field label="Session title">
            <input
              name="title"
              autoFocus
              defaultValue={overlay.session.title}
              maxLength={100}
              required
            />
          </Field>
          <Field label="Linked task ID">
            <input name="task" defaultValue={overlay.session.linkedTaskId ?? ""} maxLength={100} />
          </Field>
          <Field label="Next action">
            <input name="next" defaultValue={overlay.session.nextAction} maxLength={1000} />
          </Field>
          <Field label="Notes">
            <textarea
              name="notes"
              defaultValue={overlay.session.notes}
              rows={5}
              maxLength={10000}
            />
          </Field>
        </FormModal>
      );
    case "quick":
      return (
        <FormModal
          title={overlay.command ? "Edit quick command" : "New quick command"}
          submitLabel="Save command"
          onClose={onClose}
          onSubmit={(data) =>
            handlers.onQuick(
              formText(data, "name"),
              formText(data, "command"),
              formText(data, "scope") || null,
              overlay.command?.id,
            )
          }
        >
          <Field label="Name">
            <input
              name="name"
              autoFocus
              required
              defaultValue={overlay.command?.label}
              maxLength={100}
            />
          </Field>
          <Field label="Command">
            <textarea
              name="command"
              rows={3}
              required
              defaultValue={overlay.command?.command}
              maxLength={8192}
            />
          </Field>
          <Field label="Scope">
            <select
              name="scope"
              defaultValue={
                overlay.command
                  ? (overlay.command.projectId ?? "")
                  : (handlers.activeProject?.id ?? "")
              }
            >
              <option value="">Global</option>
              {handlers.state?.projects
                .filter((project) => !project.archived)
                .map((project) => (
                  <option key={project.id} value={project.id}>
                    {project.name}
                  </option>
                ))}
            </select>
          </Field>
        </FormModal>
      );
    case "run":
      return (
        <FormModal
          title={`Run ${overlay.command.label}`}
          submitLabel="Run command"
          onClose={onClose}
          onSubmit={(data) =>
            handlers.onRun(overlay.command, formText(data, "destination") === "split")
          }
        >
          <code className="path-output">{overlay.command.command}</code>
          <Field label="Run in">
            <select name="destination" defaultValue="split">
              <option value="split">New split</option>
              <option value="focused">Focused terminal</option>
            </select>
          </Field>
        </FormModal>
      );
    case "confirm":
      return (
        <FormModal
          title={overlay.title}
          description={overlay.description}
          submitLabel={overlay.label}
          onClose={onClose}
          onSubmit={overlay.run}
          destructive
          {...(overlay.focusSubmit ? { focusSubmit: true } : {})}
        />
      );
  }
}
