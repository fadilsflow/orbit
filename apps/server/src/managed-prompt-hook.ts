import { randomUUID } from "node:crypto";
import { constants } from "node:fs";
import { link, lstat, mkdir, open, realpath, rename, unlink, writeFile } from "node:fs/promises";
import { homedir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

export const promptHookCommand = [
  process.execPath,
  fileURLToPath(new URL("./prompt-title-hook.ts", import.meta.url)),
]
  .map((path) =>
    process.platform === "win32" ? `"${path}"` : "'" + path.replaceAll("'", "'\\''") + "'",
  )
  .join(" ");

const name = "orbit-prompt-title";
const claudeEvents = [
  "UserPromptSubmit",
  "Stop",
  "PermissionRequest",
  "PostToolUse",
  "PostToolUseFailure",
  "SessionEnd",
];
const hook = (provider: "claude" | "antigravity", event?: string) => ({
  type: "command",
  command:
    promptHookCommand +
    " " +
    provider +
    (provider === "antigravity" && event === "Stop" ? " Stop" : ""),
  timeout: 5,
});
const record = (value: unknown) =>
  value && typeof value === "object" && !Array.isArray(value)
    ? (value as Record<string, unknown>)
    : undefined;

export function claudePromptArgs(args: ReadonlyArray<string>) {
  if (args.some((arg) => /^--settings(?:=|$)/.test(arg))) return [...args];
  return [
    "--settings",
    JSON.stringify({
      hooks: Object.fromEntries(
        claudeEvents.map((event) => [event, [{ hooks: [hook("claude")] }]]),
      ),
    }),
    ...args,
  ];
}

function appendHooks(
  config: Record<string, unknown>,
  provider: "claude" | "antigravity",
  events: ReadonlyArray<string>,
) {
  if (config.disableAllHooks === true) return false;
  const hooks = record(config.hooks);
  if ("hooks" in config && !hooks) throw new Error("Invalid provider hooks");
  const updated = { ...hooks };
  let changed = false;
  for (const event of events) {
    const groups = hooks?.[event] ?? [];
    if (!Array.isArray(groups)) throw new Error("Invalid provider hook list");
    const handler = hook(provider, event);
    if (
      groups.some((group: unknown) => {
        const handlers = record(group)?.hooks;
        return (
          Array.isArray(handlers) &&
          handlers.some((entry: unknown) => record(entry)?.command === handler.command)
        );
      })
    )
      continue;
    updated[event] = [...groups, { hooks: [handler] }];
    changed = true;
  }
  if (changed) config.hooks = updated;
  return changed;
}

export function ensureClaudePromptHook(home = homedir()) {
  return updateHookConfig(home, [".claude"], "settings.json", (config) =>
    appendHooks(config, "claude", claudeEvents),
  );
}

export function ensureAntigravityPromptHook(home = homedir()) {
  return updateHookConfig(home, [".gemini", "config"], "hooks.json", (config) => {
    if ("hooks" in config) return appendHooks(config, "antigravity", ["UserPromptSubmit", "Stop"]);
    const bundle = record(config[name]);
    if (bundle?.enabled === false || (Object.hasOwn(config, name) && !bundle)) return false;
    let changed = false;
    const updated = { ...bundle };
    for (const event of ["PreInvocation", "PostInvocation", "Stop"]) {
      const handler = hook("antigravity", event);
      const existing: unknown = bundle?.[event];
      if (existing !== undefined && !Array.isArray(existing))
        throw new Error("Invalid Antigravity hook list");
      const handlers: unknown[] = existing ?? [];
      if (handlers.some((entry) => record(entry)?.command === handler.command)) continue;
      updated[event] = [
        ...handlers.filter((entry) => record(entry)?.command !== promptHookCommand),
        handler,
      ];
      changed = true;
    }
    if (!changed) return false;
    config[name] = updated;
    return true;
  });
}

const absent = (cause: unknown) => (cause as NodeJS.ErrnoException).code === "ENOENT";

async function updateHookConfig(
  home: string,
  folders: ReadonlyArray<string>,
  filename: string,
  update: (config: Record<string, unknown>) => boolean,
) {
  let directory = await realpath(home);
  for (const component of folders) {
    directory = join(directory, component);
    await mkdir(directory, { mode: 0o700 }).catch((cause: NodeJS.ErrnoException) => {
      if (cause.code !== "EEXIST") throw cause;
    });
    if (!(await lstat(directory)).isDirectory() || (await realpath(directory)) !== directory)
      throw new Error("Provider hook directory is not a regular directory");
  }

  const path = join(directory, filename);
  const file = await open(
    path,
    constants.O_RDONLY | constants.O_NOFOLLOW | constants.O_NONBLOCK,
  ).catch((cause: unknown) => {
    if (!absent(cause)) throw cause;
    return undefined;
  });
  let config: Record<string, unknown> = {};
  let previous;
  if (file) {
    try {
      previous = await file.stat();
      if (
        !previous.isFile() ||
        previous.nlink !== 1 ||
        previous.size > 256 * 1024 ||
        (process.getuid && previous.uid !== process.getuid())
      )
        throw new Error("Provider hook configuration is not a regular owned file");
      const data: unknown = JSON.parse(await file.readFile("utf8"));
      if (!data || typeof data !== "object" || Array.isArray(data))
        throw new Error("Provider hook configuration must be a JSON object");
      config = { ...data };
    } finally {
      await file.close();
    }
  }

  if (!update(config)) return;
  const temporary = join(directory, `.orbit-hooks-${randomUUID()}.json`);
  await writeFile(temporary, JSON.stringify(config, null, 2) + "\n", { flag: "wx", mode: 0o600 });
  try {
    const current = await lstat(path).catch((cause: unknown) => {
      if (!absent(cause)) throw cause;
      return undefined;
    });
    if (
      current?.ino !== previous?.ino ||
      current?.dev !== previous?.dev ||
      current?.mtimeMs !== previous?.mtimeMs ||
      current?.size !== previous?.size
    )
      throw new Error("Provider hooks changed during setup");
    if (previous) await rename(temporary, path);
    else await link(temporary, path);
  } finally {
    await unlink(temporary).catch((cause: unknown) => {
      if (!absent(cause)) throw cause;
    });
  }
}
