import { binding, effectiveShortcut } from "./keybindings.ts";
import { ade, errorMessage } from "@orbit/client-runtime/ade";
import {
  defaultPreferences,
  presets,
  shortcutDefaults,
  type AdeState,
  type Preferences,
  type ShortcutAction,
} from "@orbit/contracts/ade";
import type { TerminalPreset } from "@orbit/contracts/domain";
import { Button } from "@orbit/ui/button";
import { Database, Keyboard, Palette, Zap } from "lucide-react";
import { useState, type ReactNode } from "react";
import { WorkspaceIcon } from "./workspace-icons.tsx";
import { Field, formText, presetName, shortcutLabel } from "./chrome.tsx";

const sections = [
  { id: "appearance", label: "Appearance", Icon: Palette },
  { id: "launch", label: "Launch presets", Icon: () => <WorkspaceIcon name="terminal" /> },
  { id: "keyboard", label: "Keyboard", Icon: Keyboard },
  { id: "commands", label: "Quick commands", Icon: Zap },
  { id: "data", label: "Local data", Icon: Database },
] as const;
export type SettingsSection = (typeof sections)[number]["id"];
const shortcutNames: Record<ShortcutAction, string> = {
  palette: "Command palette",
  newSession: "New shell tab",
  search: "Find in terminal",
  splitRight: "Split right",
  splitDown: "Split down",
  nextPane: "Next pane",
  previousPane: "Previous pane",
  maximize: "Maximize or restore pane",
  closePane: "Close pane",
  nextTab: "Next terminal tab",
  previousTab: "Previous terminal tab",
  recentTab: "Previous recent terminal tab",
  renameTab: "Rename terminal tab",
  workspaceBack: "Previous workspace",
  workspaceForward: "Next workspace in history",
  sidebar: "Toggle sidebar",
  git: "Toggle source control",
  settings: "Open settings",
};
export function SettingsNavigation({
  section,
  onSection,
  onBack,
}: {
  section: SettingsSection;
  onSection: (section: SettingsSection) => void;
  onBack: () => void;
}) {
  const [query, setQuery] = useState("");
  const matches = sections.filter((item) =>
    item.label.toLowerCase().includes(query.trim().toLowerCase()),
  );
  return (
    <div className="settings-sidebar">
      <div className="settings-search search-field">
        <WorkspaceIcon name="search" />
        <input
          aria-label="Search settings"
          placeholder="Search settings"
          data-sidebar-search
          value={query}
          onChange={(event) => setQuery(event.target.value)}
        />
        <kbd>/</kbd>
      </div>
      <nav aria-label="Settings navigation">
        {matches.map(({ id, label, Icon }) => (
          <button
            key={id}
            type="button"
            aria-current={section === id ? "page" : undefined}
            onClick={() => onSection(id)}
          >
            <Icon />
            {label}
          </button>
        ))}
        {!matches.length && <p className="sidebar-empty">No matching settings.</p>}
      </nav>
      <button type="button" className="settings-back" onClick={onBack}>
        <WorkspaceIcon name="back" /> Back to workspace <kbd>Esc</kbd>
      </button>
    </div>
  );
}

function PromptTitleSetup({
  preset,
  command,
}: {
  preset: "codex" | "antigravity" | "claude";
  command: string;
}) {
  const nativeAntigravity = preset === "antigravity";
  const file = nativeAntigravity
    ? "~/.gemini/config/hooks.json"
    : preset === "claude"
      ? "~/.claude/settings.json"
      : "~/.codex/hooks.json";
  const handler = {
    type: "command",
    command: preset === "codex" ? command : command + " " + preset,
    timeout: 5,
  };
  const config = nativeAntigravity
    ? { "orbit-prompt-title": { PreInvocation: [handler], PostInvocation: [handler] } }
    : { hooks: { UserPromptSubmit: [{ hooks: [handler] }] } };
  return (
    <details className="settings-card prompt-title-setup">
      <summary>Automatic session titles</summary>
      <p>
        Orbit titles an unnamed session from its first prompt. Use this hook for custom launches
        that do not pick up automatic titles. Merge it into <code>{file}</code> and restart the
        agent.
      </p>
      {preset === "codex" && (
        <p>
          Open <code>/hooks</code> in Codex to trust the hook.
        </p>
      )}
      <textarea
        aria-label="Prompt title hook configuration"
        readOnly
        rows={8}
        value={JSON.stringify(config, null, 2)}
      />
    </details>
  );
}

export function Settings({
  section,
  leading,
  state,
  preferences,
  save,
  refresh,
  editCommand,
  deleteCommand,
  clearSnapshots,
}: {
  section: SettingsSection;
  leading?: ReactNode;
  state: AdeState | null;
  preferences: Preferences;
  save: (next: Partial<Preferences>) => Promise<void>;
  refresh: () => Promise<void>;
  editCommand: (id?: string) => void;
  deleteCommand: (id: string) => void;
  clearSnapshots: () => void;
}) {
  const [preset, setPreset] = useState<TerminalPreset>("shell");
  const [verification, setVerification] = useState("");
  const [draft, setDraft] = useState<Readonly<Record<string, string>>>(preferences.shortcuts);
  const [error, setError] = useState("");
  const [message, setMessage] = useState("");
  const [busy, setBusy] = useState(false);

  function commit(run: () => Promise<void>) {
    setBusy(true);
    setError("");
    setMessage("");
    void run()
      .then(
        () => setMessage("Saved"),
        (cause: unknown) => setError(errorMessage(cause)),
      )
      .finally(() => setBusy(false));
  }

  const config = preferences.presets[preset];
  return (
    <main className="settings-layout">
      <header className="settings-top">
        {leading}
        <span>Settings</span>
        <span aria-hidden="true">/</span>
        <h1>{sections.find((item) => item.id === section)?.label}</h1>
      </header>
      <div className="settings-main">
        <div className="settings-content">
          {error && (
            <p className="inline-error" role="alert">
              {error}
            </p>
          )}
          {message && (
            <p className="settings-saved" role="status">
              {message}
            </p>
          )}
          {section === "appearance" && (
            <form
              className="settings-form"
              onSubmit={(event) => {
                event.preventDefault();
                const values = new FormData(event.currentTarget);
                commit(() =>
                  save({
                    theme: formText(values, "theme") as Preferences["theme"],
                    fontFamily: formText(values, "font"),
                    fontSize: Number(values.get("size")),
                    lineHeight: Number(values.get("line")),
                    scrollback: Number(values.get("scroll")),
                    webgl: values.has("webgl"),
                  }),
                );
              }}
            >
              <div className="settings-card">
                <Field label="App theme">
                  <select name="theme" defaultValue={preferences.theme}>
                    <option value="system">Follow system</option>
                    <option value="dark">Dark</option>
                    <option value="light">Light</option>
                  </select>
                </Field>
              </div>
              <div className="settings-card">
                <h3>Terminal appearance</h3>
                <Field label="Font family">
                  <input
                    name="font"
                    defaultValue={preferences.fontFamily}
                    maxLength={180}
                    required
                  />
                </Field>
                <div className="field-grid">
                  <Field label="Font size">
                    <input
                      type="number"
                      name="size"
                      min="9"
                      max="28"
                      defaultValue={preferences.fontSize}
                      required
                    />
                  </Field>
                  <Field label="Line height">
                    <input
                      type="number"
                      name="line"
                      min="1"
                      max="2"
                      step="0.05"
                      defaultValue={preferences.lineHeight}
                      required
                    />
                  </Field>
                  <Field
                    label="Scrollback lines"
                    hint="Server history limit applies to new terminals."
                  >
                    <input
                      type="number"
                      name="scroll"
                      min="100"
                      max="10000"
                      defaultValue={preferences.scrollback}
                      required
                    />
                  </Field>
                </div>
                <label className="checkbox-row">
                  <input type="checkbox" name="webgl" defaultChecked={preferences.webgl} /> Enable
                  WebGL for single-pane tabs
                </label>
              </div>
              <Button className="primary" type="submit" disabled={busy}>
                Save appearance
              </Button>
            </form>
          )}
          {section === "launch" && (
            <div className="settings-form">
              <div className="segmented" aria-label="Launch presets">
                {presets.map((value) => (
                  <button
                    type="button"
                    key={value}
                    aria-pressed={value === preset}
                    onClick={() => {
                      setPreset(value);
                      setVerification("");
                    }}
                  >
                    {presetName[value]}
                  </button>
                ))}
              </div>
              <form
                key={preset}
                className="settings-form"
                onSubmit={(event) => {
                  event.preventDefault();
                  const values = new FormData(event.currentTarget);
                  commit(() =>
                    save({
                      presets: {
                        ...preferences.presets,
                        [preset]: {
                          executable: formText(values, "executable"),
                          args: formText(values, "args").split("\n").filter(Boolean),
                        },
                      },
                    }),
                  );
                }}
              >
                <div className="settings-card">
                  <Field
                    label="Executable"
                    hint={
                      preset === "shell" || preset === "custom"
                        ? "Empty uses your login shell."
                        : "Empty uses the installed " + preset + " CLI."
                    }
                  >
                    <input
                      name="executable"
                      defaultValue={config.executable}
                      placeholder={preset === "shell" || preset === "custom" ? "$SHELL" : preset}
                    />
                  </Field>
                  <Field label="Arguments" hint="Enter one argument per line.">
                    <textarea name="args" defaultValue={config.args.join("\n")} rows={5} />
                  </Field>
                  <div className="settings-actions">
                    <Button className="primary" type="submit" disabled={busy}>
                      Save preset
                    </Button>
                    <Button
                      type="button"
                      variant="outline"
                      disabled={busy}
                      onClick={() => {
                        setVerification("Checking saved executable…");
                        void ade.availability(preset).then(
                          (value) =>
                            setVerification(
                              value.resolved ?? `${value.executable} was not found on PATH`,
                            ),
                          (cause: unknown) => setVerification(errorMessage(cause)),
                        );
                      }}
                    >
                      Check saved executable
                    </Button>
                  </div>
                  {verification && <output className="path-output">{verification}</output>}
                </div>
              </form>
              {state?.promptHookCommand &&
                (preset === "codex" || preset === "antigravity" || preset === "claude") && (
                  <PromptTitleSetup preset={preset} command={state.promptHookCommand} />
                )}
            </div>
          )}
          {section === "keyboard" && (
            <div className="settings-form">
              <div className="settings-card keyboard-map">
                <p>
                  Focus a shortcut field and press a combination with{" "}
                  {shortcutLabel("Mod+").replace("+", "")}.
                </p>
                {(Object.keys(shortcutDefaults) as ShortcutAction[]).map((action) => (
                  <label key={action}>
                    <span>{shortcutNames[action]}</span>
                    <input
                      aria-label={shortcutNames[action]}
                      data-shortcut
                      readOnly
                      value={shortcutLabel(effectiveShortcut(action, draft))}
                      onKeyDown={(event) => {
                        const value = binding(event.nativeEvent);
                        if (value) {
                          event.preventDefault();
                          event.stopPropagation();
                          setDraft((old) => ({ ...old, [action]: value }));
                        }
                      }}
                    />
                  </label>
                ))}
              </div>
              <div className="settings-actions">
                <Button
                  className="primary"
                  disabled={busy}
                  onClick={() => commit(() => save({ shortcuts: draft }))}
                >
                  Save shortcuts
                </Button>
                <Button
                  variant="outline"
                  disabled={busy}
                  onClick={() => {
                    setDraft(defaultPreferences.shortcuts);
                    commit(() => save({ shortcuts: defaultPreferences.shortcuts }));
                  }}
                >
                  Reset shortcuts
                </Button>
              </div>
            </div>
          )}
          {section === "commands" && (
            <div className="settings-form">
              <div className="settings-card">
                {!state?.commands.length && (
                  <p>Save a command to run it from the palette or terminal toolbar.</p>
                )}
                {state?.commands.map((command) => (
                  <div className="command-row" key={command.id}>
                    <div>
                      <strong>{command.label}</strong>
                      <code>{command.command}</code>
                      <small>
                        {state.projects.find((project) => project.id === command.projectId)?.name ??
                          "Global"}
                      </small>
                    </div>
                    <Button variant="ghost" onClick={() => editCommand(command.id)}>
                      Edit
                    </Button>
                    <Button variant="ghost" onClick={() => deleteCommand(command.id)}>
                      Delete
                    </Button>
                  </div>
                ))}
              </div>
              <Button className="primary" onClick={() => editCommand()}>
                New quick command
              </Button>
            </div>
          )}
          {section === "data" && (
            <div className="settings-form">
              <div className="settings-card">
                <h3>SQLite database</h3>
                <code className="path-output">{state?.dbPath ?? "Runtime unavailable"}</code>
                <dl className="data-summary">
                  <div>
                    <dt>Active PTYs</dt>
                    <dd>{state?.activePtys ?? "—"}</dd>
                  </div>
                  <div>
                    <dt>Saved snapshots</dt>
                    <dd>{state?.snapshotCount ?? "—"}</dd>
                  </div>
                </dl>
              </div>
              <div className="settings-actions">
                <Button variant="outline" onClick={clearSnapshots} disabled={!state?.snapshotCount}>
                  Clear exited snapshots
                </Button>
                <Button
                  variant="ghost"
                  onClick={() =>
                    void refresh().catch((cause: unknown) => setError(errorMessage(cause)))
                  }
                >
                  Refresh counts
                </Button>
              </div>
            </div>
          )}
        </div>
      </div>
    </main>
  );
}
