import { constants } from "node:fs";
import { open, realpath } from "node:fs/promises";
import { homedir } from "node:os";
import { join } from "node:path";
import type { promptHookEvent } from "./prompt-title.ts";

export function firstExplicitAntigravityPrompt(data: string) {
  for (const line of data.split("\n")) {
    if (!line) continue;
    try {
      const value: unknown = JSON.parse(line);
      if (!value || typeof value !== "object") continue;
      const { source, type, content } = value as Record<string, unknown>;
      if (
        !["USER_EXPLICIT", "USER"].includes(String(source)) ||
        !["USER_INPUT", "REQUEST"].includes(String(type)) ||
        typeof content !== "string"
      )
        continue;
      const wrapped = /<USER_REQUEST>([\s\S]*?)<\/USER_REQUEST>/.exec(content);
      const text = (wrapped?.[1] ?? content).trim();
      if (text && !text.startsWith("/")) return text;
    } catch {
      // A writer can leave the final line incomplete until the next invocation.
    }
  }
  return undefined;
}

export async function firstAntigravityPrompt(
  event: NonNullable<ReturnType<typeof promptHookEvent>>,
) {
  if (!("transcript" in event) || !event.transcript) return;
  const { path, conversation } = event.transcript;
  if (!/^[a-f\d]{8}(?:-[a-f\d]{4}){3}-[a-f\d]{12}$/i.test(conversation)) return;
  try {
    const home = await realpath(homedir());
    const expected = ["antigravity-cli", "antigravity"]
      .map((application) =>
        join(
          home,
          ".gemini",
          application,
          "brain",
          conversation,
          ".system_generated",
          "logs",
          "transcript.jsonl",
        ),
      )
      .find((candidate) => path === candidate || path === "~" + candidate.slice(home.length));
    if (!expected || (await realpath(expected)) !== expected) return;
    const file = await open(
      expected,
      constants.O_RDONLY | constants.O_NOFOLLOW | constants.O_NONBLOCK,
    );
    try {
      const stat = await file.stat();
      if (!stat.isFile() || (process.getuid && stat.uid !== process.getuid())) return;
      const buf = Buffer.alloc(Math.min(stat.size, 512 * 1024));
      const { bytesRead } = await file.read(buf, 0, buf.length, 0);
      return firstExplicitAntigravityPrompt(buf.toString("utf8", 0, bytesRead));
    } finally {
      await file.close();
    }
  } catch (cause) {
    if ((cause as NodeJS.ErrnoException).code !== "ENOENT")
      console.error("Orbit could not read the Antigravity prompt transcript");
  }
  return undefined;
}
