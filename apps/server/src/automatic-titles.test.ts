import { spawn } from "node:child_process";
import { once } from "node:events";
import { createServer } from "node:http";
import { mkdtemp, mkdir, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { PassThrough } from "node:stream";
import { expect, it } from "vite-plus/test";
import {
  codexActivityFromRollout,
  codexOpenRollouts,
  codexTitleFromRollout,
} from "./codex-prompt.ts";
import {
  claudePromptArgs,
  ensureAntigravityPromptHook,
  ensureClaudePromptHook,
} from "./managed-prompt-hook.ts";

import { firstExplicitAntigravityPrompt } from "./antigravity-prompt.ts";
import { promptHookEvent, readPromptHook } from "./prompt-title.ts";

it("keeps the root Antigravity turn working until a fully idle Stop", () => {
  expect(promptHookEvent({ hookEventName: "PreInvocation" }, true)?.activity).toBe("working");
  expect(promptHookEvent({ hookEventName: "PostInvocation" }, true)?.activity).toBeUndefined();
  expect(promptHookEvent({ hookEventName: "Stop", fullyIdle: false }, true)?.activity).toBe(
    "working",
  );
  expect(promptHookEvent({ hookEventName: "Stop", fullyIdle: true }, true)?.activity).toBe("done");
  expect(
    promptHookEvent(
      { hookEventName: "Stop", conversationId: "child", rootConversationId: "root" },
      true,
    ),
  ).toBeUndefined();
});

it("reads Codex turn boundaries without treating a stale turn or a partial line as done", () => {
  const row = (type: string, turn_id: string) => ({
    type: "event_msg",
    payload: { type, turn_id },
  });
  const stream = jsonLines(row("task_started", "current"), row("task_complete", "old"));
  expect(codexActivityFromRollout(stream + JSON.stringify(row("task_complete", "current")))).toBe(
    "working",
  );
  expect(codexActivityFromRollout(stream + jsonLines(row("task_complete", "current")))).toBe(
    "done",
  );
  expect(codexActivityFromRollout(stream + jsonLines(row("turn_aborted", "current")))).toBe("done");
});

const cwd = "/projects/orbit";
const jsonLines = (...records: ReadonlyArray<unknown>) =>
  records.map((record) => JSON.stringify(record)).join("\n") + "\n";

it("uses the first submitted Codex prompt and rejects another checkout or a child-agent record", () => {
  const header = { type: "session_meta", payload: { source: "vscode", cwd } };
  const modern = {
    type: "event_msg",
    payload: {
      type: "item_completed",
      item: { type: "UserMessage", content: [{ type: "text", text: "Add a search filter" }] },
    },
  };
  const old = { type: "event_msg", payload: { type: "user_message", message: "Second message" } };
  expect(codexTitleFromRollout(jsonLines(header, modern, old), cwd)).toBe("Add a search filter");
  expect(codexTitleFromRollout(jsonLines(header, old), cwd)).toBe("Second message");
  expect(codexTitleFromRollout(jsonLines(header, modern), "/other")).toBeUndefined();
  expect(
    codexTitleFromRollout(
      jsonLines(
        {
          ...header,
          payload: { cwd, source: { subagent: "review" } },
        },
        modern,
      ),
      cwd,
    ),
  ).toBeUndefined();
  expect(codexTitleFromRollout(jsonLines(header) + JSON.stringify(modern), cwd)).toBeUndefined();
});

it("accepts only Codex rollout files held open for writing in the observed process", () => {
  const directory = "/home/test/.codex/sessions";
  const path =
    directory +
    "/2026/12/22/rollout-2026-12-22T08-00-00-01a29b56-f42d-71e0-bdf0-b1e966aeb863.jsonl";
  const result = codexOpenRollouts(
    [
      "p101",
      "\nf10",
      "ar",
      "n" + path,
      "\nf11",
      "au",
      "n" + path,
      "\nf12",
      "au",
      "n" + path.replace(directory, directory + "-elsewhere"),
      "\np102",
      "\nf14",
      "ar",
      "n" + path,
    ].join("\0"),
    directory,
  );
  expect([...result]).toEqual([[101, [path]]]);
});

it.skipIf(process.platform === "win32")(
  "adds the Antigravity hook once and preserves the user's hooks",
  async () => {
    const home = await mkdtemp(join(tmpdir(), "orbit-managed-hooks-"));
    try {
      const directory = join(home, ".gemini", "config");
      await mkdir(directory, { recursive: true });
      const path = join(directory, "hooks.json");
      const custom = { audit: { Stop: [{ command: "existing-hook" }] } };
      await writeFile(path, JSON.stringify(custom));
      await ensureAntigravityPromptHook(home);
      const installed = await readFile(path, "utf8");
      expect(JSON.parse(installed)).toMatchObject({
        ...custom,
        "orbit-prompt-title": { PreInvocation: [expect.objectContaining({ type: "command" })] },
      });
      await ensureAntigravityPromptHook(home);
      expect(await readFile(path, "utf8")).toBe(installed);
      await writeFile(path, "{invalid}");
      await expect(ensureAntigravityPromptHook(home)).rejects.toThrow();
      expect(await readFile(path, "utf8")).toBe("{invalid}");
    } finally {
      await rm(home, { recursive: true, force: true });
    }
  },
);

it("passes Claude a session-only hook and preserves explicit settings", () => {
  const args = claudePromptArgs(["--model", "test"]);
  expect(args[0]).toBe("--settings");
  expect(args[1]).toContain("UserPromptSubmit");
  expect(args.slice(2)).toEqual(["--model", "test"]);
  expect(claudePromptArgs(["--settings=custom.json"])).toEqual(["--settings=custom.json"]);
});

it("reads a complete native hook payload while its stdin remains open", async () => {
  const input = new PassThrough();
  const event = readPromptHook(input, true);
  input.write('{"hook_event_name":"PreInvocation","last_user_input":"Fix the ');
  input.write('title","conversation_id":"parent","root_conversation_id":"parent"}');
  await expect(event).resolves.toMatchObject({ prompt: "Fix the title" });
  expect(input.writableEnded).toBe(false);
  input.destroy();
});

it("only uses the earliest explicit user record from an Antigravity transcript", () => {
  expect(
    firstExplicitAntigravityPrompt(
      jsonLines(
        { source: "SYSTEM", type: "REQUEST", content: "ignore setup" },
        { source: "USER_EXPLICIT", type: "USER_INPUT", content: "/help" },
        {
          source: "USER_EXPLICIT",
          type: "USER_INPUT",
          content: "Prefix <USER_REQUEST>First question</USER_REQUEST>",
        },
        { source: "USER", type: "REQUEST", content: "Follow-up" },
      ),
    ),
  ).toBe("First question");
});

it.skipIf(process.platform === "win32")(
  "merges Claude prompt hooks without removing custom hooks",
  async () => {
    const home = await mkdtemp(join(tmpdir(), "orbit-claude-hooks-"));
    try {
      const directory = join(home, ".claude");
      await mkdir(directory);
      const file = join(directory, "settings.json");
      const existing = {
        hooks: { UserPromptSubmit: [{ hooks: [{ type: "command", command: "existing" }] }] },
      };
      await writeFile(file, JSON.stringify(existing));
      await ensureClaudePromptHook(home);
      await ensureClaudePromptHook(home);
      const result = JSON.parse(await readFile(file, "utf8"));
      expect(result.hooks.UserPromptSubmit).toHaveLength(2);
      expect(result.hooks.UserPromptSubmit[0]).toEqual(existing.hooks.UserPromptSubmit[0]);
      expect(result.hooks.UserPromptSubmit[1].hooks[0].command).toMatch(
        /prompt-title-hook\.ts' claude$/,
      );
    } finally {
      await rm(home, { recursive: true, force: true });
    }
  },
);

it("the native hook process replies and exits even if the launcher keeps stdin open", async () => {
  let posted = "";
  const server = createServer((request, response) => {
    request.on("data", (data: Buffer) => {
      posted += data.toString();
    });
    request.on("end", () => {
      response.end("{}");
    });
  }).listen(0, "127.0.0.1");
  await once(server, "listening");
  const address = server.address();
  if (!address || typeof address === "string") throw new Error("No test port");
  const hook = spawn(
    process.execPath,
    [new URL("./prompt-title-hook.ts", import.meta.url).pathname, "antigravity"],
    {
      env: {
        ...process.env,
        ORBIT_PROMPT_PORT: String(address.port),
        ORBIT_PROMPT_SESSION: "fixture",
        ORBIT_PROMPT_TOKEN: "fixture",
      },
    },
  );
  let stdout = "";
  hook.stdout.on("data", (data: Buffer) => {
    stdout += data.toString();
  });
  const exit = once(hook, "exit");
  try {
    hook.stdin.write(
      JSON.stringify({ hookEventName: "PreInvocation", lastUserInput: "First prompt" }),
    );
    await expect.poll(() => hook.exitCode, { timeout: 3500 }).toBe(0);
    expect(JSON.parse(stdout)).toEqual({});
    expect(JSON.parse(posted)).toEqual({
      sessionId: "fixture",
      token: "fixture",
      title: "First prompt",
      provider: "antigravity",
      activity: "working",
    });
  } finally {
    hook.stdin.end();
    if (hook.exitCode === null) hook.kill();
    await exit;
    server.closeAllConnections();
    await new Promise<void>((resolve) => server.close(() => resolve()));
  }
});
