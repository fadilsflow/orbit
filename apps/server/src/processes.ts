import { access, readlink, stat } from "node:fs/promises";
import { constants } from "node:fs";
import { execFile } from "node:child_process";
import { delimiter, isAbsolute, join } from "node:path";
import { promisify } from "node:util";
import { setTimeout as delay } from "node:timers/promises";
import { presetLabels, type Preferences } from "@orbit/contracts/ade";
import type { TerminalAgent, TerminalPreset, TerminalResume } from "@orbit/contracts/domain";
import type { ProviderCapability } from "@orbit/contracts/tasks";
import type { IPty } from "node-pty";

const exec = promisify(execFile);
export const shell = () =>
  process.env.SHELL ||
  (process.platform === "win32" ? process.env.ComSpec || "cmd.exe" : "/bin/sh");

export type LaunchOptions = {
  readonly initialPrompt?: string | undefined;
  readonly assignedSessionId?: string | undefined;
};

export function launchConfig(
  preferences: Preferences,
  preset: TerminalPreset,
  command?: string | null,
  resume?: TerminalResume,
  options?: LaunchOptions,
) {
  const config = preferences.presets[preset];
  const executable =
    config.executable.trim() ||
    (preset === "shell" || preset === "custom"
      ? shell()
      : preset === "antigravity"
        ? "agy"
        : preset);
  const prompt = options?.initialPrompt?.trim() || "";
  if (preset === "codex" && resume) {
    return {
      executable,
      args: [
        ...config.args,
        "resume",
        ...(resume.id ? [resume.id] : []),
        ...(prompt ? [prompt] : []),
      ],
    };
  }
  if (preset === "antigravity" && resume?.id) {
    return {
      executable,
      args: [
        ...config.args,
        "--conversation",
        resume.id,
        ...(prompt ? ["--prompt-interactive", prompt] : []),
      ],
    };
  }
  if (preset === "claude" && resume?.id) {
    return {
      executable,
      args: [...config.args, "--resume", resume.id, ...(prompt ? [prompt] : [])],
    };
  }
  if (preset === "opencode" && resume?.id) {
    return {
      executable,
      args: [...config.args, "--session", resume.id, ...(prompt ? ["--prompt", prompt] : [])],
    };
  }
  if (preset === "codex") {
    return { executable, args: [...config.args, ...(prompt ? [prompt] : [])] };
  }
  if (preset === "claude") {
    const args = [...config.args];
    if (
      options?.assignedSessionId &&
      !args.some((arg) => arg === "--session-id" || arg.startsWith("--session-id="))
    ) {
      args.push("--session-id", options.assignedSessionId);
    }
    if (prompt) args.push(prompt);
    return { executable, args };
  }
  if (preset === "antigravity") {
    return {
      executable,
      args: [...config.args, ...(prompt ? ["--prompt-interactive", prompt] : [])],
    };
  }
  if (preset === "opencode") {
    return {
      executable,
      args: [...config.args, ...(prompt ? ["--prompt", prompt] : [])],
    };
  }
  if (preset !== "custom" || !command?.trim()) return { executable, args: Array.from(config.args) };
  const windows = process.platform === "win32";
  return {
    executable,
    args: [...config.args, ...(windows ? ["/d", "/s", "/c"] : ["-c"]), command],
  };
}

const providerMeta: Readonly<
  Record<
    TerminalAgent,
    Omit<ProviderCapability, "provider" | "label" | "executable" | "resolved" | "available">
  >
> = {
  codex: {
    supportsInitialPrompt: true,
    supportsExactResume: true,
    supportsAssignedSessionId: false,
    supportsResumePicker: true,
    resumeNote: "Resumes exact rollout UUID via `codex resume <id>`.",
  },
  claude: {
    supportsInitialPrompt: true,
    supportsExactResume: true,
    supportsAssignedSessionId: true,
    supportsResumePicker: true,
    resumeNote: "Assigns `--session-id <uuid>` on launch; resumes via `claude --resume <id>`.",
  },
  antigravity: {
    supportsInitialPrompt: true,
    supportsExactResume: true,
    supportsAssignedSessionId: false,
    supportsResumePicker: false,
    resumeNote: "Captures conversation UUID from hook; resumes via `agy --conversation <id>`.",
  },
  opencode: {
    supportsInitialPrompt: true,
    supportsExactResume: true,
    supportsAssignedSessionId: false,
    supportsResumePicker: false,
    resumeNote: "Verifies session exists before resuming via `opencode --session <id>`.",
  },
};

export async function providerCapabilities(
  preferences: Preferences,
): Promise<ReadonlyArray<ProviderCapability>> {
  const list: ReadonlyArray<TerminalAgent> = ["codex", "claude", "antigravity", "opencode"];
  return Promise.all(
    list.map(async (provider) => {
      const { executable } = launchConfig(preferences, provider);
      const resolved = await findExecutable(executable);
      return {
        provider,
        label: presetLabels[provider],
        executable,
        resolved,
        available: Boolean(resolved),
        ...providerMeta[provider],
      };
    }),
  );
}

export async function listOpencodeSessionIds(
  executable: string,
  cwd: string,
): Promise<ReadonlyArray<string> | null> {
  try {
    const { stdout } = await exec(
      executable,
      ["session", "list", "--format", "json", "-n", "100"],
      {
        cwd,
        timeout: 3000,
        maxBuffer: 512 * 1024,
        env: terminalEnv(),
      },
    );
    const parsed: unknown = JSON.parse(stdout);
    if (!Array.isArray(parsed)) return null;
    return parsed
      .map((entry) =>
        entry && typeof entry === "object" && "id" in entry && typeof entry.id === "string"
          ? entry.id
          : null,
      )
      .filter((id): id is string => Boolean(id));
  } catch {
    return null;
  }
}

export async function verifyOpencodeSessionExists(
  executable: string,
  cwd: string,
  sessionId: string,
): Promise<"exists" | "missing" | "unknown"> {
  const ids = await listOpencodeSessionIds(executable, cwd);
  if (ids === null) return "unknown";
  return ids.includes(sessionId) ? "exists" : "missing";
}

export async function findExecutable(executable: string) {
  const windows = process.platform === "win32";
  const variations =
    windows && !/\.[a-z0-9]+$/i.test(executable)
      ? (process.env.PATHEXT || ".EXE;.COM").split(";").map((ext) => executable + ext)
      : [executable];
  const directories = (process.env.PATH ?? "").split(delimiter).filter(isAbsolute);
  const candidates = isAbsolute(executable)
    ? [executable]
    : /[/\\]/.test(executable)
      ? []
      : directories.flatMap((dir) => variations.map((name) => join(dir, name)));
  for (const path of candidates) {
    try {
      if ((await stat(path)).isFile()) {
        await access(path, windows ? constants.F_OK : constants.X_OK);
        return path;
      }
    } catch (cause) {
      if (
        !["ENOENT", "ENOTDIR", "EACCES", "EPERM"].includes(
          (cause as NodeJS.ErrnoException).code ?? "",
        )
      )
        throw cause;
    }
  }
  return null;
}

export function terminalEnv() {
  const exact =
    /^(PATH|HOME|USER|LOGNAME|SHELL|TERM|LANG|TZ|TMPDIR|TMP|TEMP|XDG_.*|LC_.*|SSH_AUTH_SOCK|SYSTEMROOT|COMSPEC|PATHEXT|APPDATA|LOCALAPPDATA|USERPROFILE|PROGRAMFILES|HOMEDRIVE|HOMEPATH)$/i;
  return {
    ...Object.fromEntries(Object.entries(process.env).filter(([key]) => exact.test(key))),
    TERM: "xterm-256color",
    COLORTERM: "truecolor",
    TERM_PROGRAM: "Orbit",
  };
}

export async function terminalDirectory(pid: number) {
  try {
    if (process.platform === "linux") return await readlink(`/proc/${pid}/cwd`);
    if (process.platform === "darwin") {
      const { stdout } = await exec(
        "/usr/sbin/lsof",
        ["-a", "-p", String(pid), "-d", "cwd", "-Fn"],
        {
          timeout: 600,
          maxBuffer: 8192,
        },
      );
      return (
        stdout
          .split("\n")
          .find((line) => line.startsWith("n"))
          ?.slice(1) ?? null
      );
    }
  } catch {
    // The PTY may have exited or the OS may withhold cwd information. Use the registered checkout.
    return null;
  }
  return null;
}

function signal(target: number, sig: NodeJS.Signals) {
  try {
    process.kill(target, sig);
  } catch (cause) {
    if ((cause as NodeJS.ErrnoException).code !== "ESRCH") throw cause;
  }
}

async function ownedGroups(pty: IPty) {
  const result = await exec("ps", ["-axo", "pid=,ppid=,pgid=,tty="], {
    timeout: 1500,
    maxBuffer: 512 * 1024,
  });
  const tty = ("pty" in pty && typeof pty.pty === "string" ? pty.pty : "")
    .replace(/^\/dev\//, "")
    .replace(/^tty(?=s\d+$)/, "");
  const rows = result.stdout
    .trim()
    .split("\n")
    .map((row) => row.trim().split(/\s+/));
  const owned = new Set([pty.pid]);
  let size = 0;
  while (size !== owned.size) {
    size = owned.size;
    for (const [pid, parent, , name] of rows) {
      if (owned.has(Number(parent)) || (tty && tty !== "??" && name === tty))
        owned.add(Number(pid));
    }
  }
  return new Set([
    pty.pid,
    ...rows.filter(([pid]) => owned.has(Number(pid))).map(([, , group]) => Number(group)),
  ]);
}

export async function stopProcessTree(pty: IPty) {
  if (process.platform === "win32") {
    pty.kill();
    return;
  }
  const groups = await ownedGroups(pty).catch((cause: unknown) => {
    console.error("Cannot inspect Orbit terminal process groups", cause);
    return new Set([pty.pid]);
  });
  for (const group of groups) if (group > 1) signal(-group, "SIGTERM");
  await delay(220);
  for (const group of groups) if (group > 1) signal(-group, "SIGKILL");
}
