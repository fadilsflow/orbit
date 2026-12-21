import { projectIcons, type LocalProject, type ProjectAppearance } from "@orbit/contracts/ade";
import { Box, Code2, Folder, GitBranch, Globe2, Rocket, Terminal } from "lucide-react";
import { useState } from "react";
import { Field } from "./chrome.tsx";

const icons = {
  folder: Folder,
  code: Code2,
  terminal: Terminal,
  branch: GitBranch,
  globe: Globe2,
  rocket: Rocket,
  box: Box,
};
const kinds = {
  icon: "Icon",
  emoji: "Emoji",
  github: "GitHub avatar",
  letters: "Letters",
};

export function projectInitials(name: string) {
  return (
    Array.from(name.replace(/[^\p{L}\p{N}]/gu, "").toUpperCase())
      .slice(0, 2)
      .join("") || "PR"
  );
}

export function ProjectMark({
  project,
}: {
  project: Pick<LocalProject, "id" | "name" | "appearance">;
}) {
  const [failedAvatar, setFailedAvatar] = useState("");
  const { appearance } = project;
  const initials = projectInitials(project.name);
  const tone =
    Array.from(project.id, (ch) => ch.codePointAt(0) ?? 0).reduce((sum, code) => sum + code, 0) % 5;
  const Icon = appearance?.kind === "icon" ? icons[appearance.value] : undefined;
  const login =
    appearance?.kind === "github" &&
    /^[a-z0-9](?:[a-z0-9-]{0,37}[a-z0-9])?$/i.test(appearance.value)
      ? appearance.value
      : "";
  return (
    <span className="project-mark" data-tone={tone} aria-hidden="true">
      {Icon ? (
        <Icon />
      ) : login && failedAvatar !== login ? (
        <img
          src={`https://github.com/${login}.png?size=64`}
          alt=""
          referrerPolicy="no-referrer"
          onError={() => setFailedAvatar(login)}
        />
      ) : appearance?.kind === "letters" || appearance?.kind === "emoji" ? (
        appearance.value || initials
      ) : (
        initials
      )}
    </span>
  );
}

export function ProjectAppearanceField({
  value,
  project,
  onChange,
}: {
  value: ProjectAppearance;
  project: LocalProject;
  onChange: (value: ProjectAppearance) => void;
}) {
  return (
    <>
      <Field label="Project icon">
        <div className="project-mark-field">
          <ProjectMark
            project={{
              ...project,
              appearance: value.kind === "github" ? { kind: "icon", value: "folder" } : value,
            }}
          />
          <select
            aria-label="Project icon"
            value={value.kind}
            onChange={(event) => {
              const kind = event.target.value;
              if (kind === "icon") onChange({ kind, value: "folder" });
              if (kind === "emoji") onChange({ kind, value: "🚀" });
              if (kind === "github") onChange({ kind, value: "" });
              if (kind === "letters") onChange({ kind, value: projectInitials(project.name) });
            }}
          >
            {Object.entries(kinds).map(([kind, label]) => (
              <option key={kind} value={kind}>
                {label}
              </option>
            ))}
          </select>
        </div>
      </Field>
      {value.kind === "icon" ? (
        <Field label="Choose an icon">
          <div className="project-icon-options" role="group" aria-label="Choose an icon">
            {projectIcons.map((name) => {
              const Icon = icons[name];
              return (
                <button
                  type="button"
                  key={name}
                  aria-pressed={value.value === name}
                  aria-label={name}
                  onClick={() => onChange({ kind: "icon", value: name })}
                >
                  <Icon />
                </button>
              );
            })}
          </div>
        </Field>
      ) : (
        <Field
          label={
            value.kind === "github"
              ? "GitHub username"
              : value.kind === "emoji"
                ? "Emoji"
                : "Letters"
          }
          {...(value.kind === "github"
            ? { hint: "Uses the public avatar for this username." }
            : {})}
        >
          <input
            type="text"
            required
            spellCheck={false}
            maxLength={value.kind === "letters" ? 6 : value.kind === "github" ? 39 : 32}
            value={value.value}
            onChange={(event) => onChange({ kind: value.kind, value: event.target.value })}
          />
        </Field>
      )}
    </>
  );
}
