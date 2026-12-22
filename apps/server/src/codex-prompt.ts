import { execFile } from "node:child_process";
import { constants } from "node:fs";
import { open, readdir, readFile, readlink, realpath } from "node:fs/promises";
import { homedir } from "node:os";
import { isAbsolute, join, relative } from "node:path";
import { promisify } from "node:util";
import type { AgentActivity } from "@orbit/contracts/domain";
import { titleFromPrompt } from "./prompt-title.ts";

const exec = promisify(execFile);
const rolloutPath = /^\d{4}[/\\]\d{2}[/\\]\d{2}[/\\]rollout-[\dT-]+-[a-f0-9-]{36}\.jsonl$/i;
const readLimit = 512 * 1024;
const activityLimit = 128 * 1024;

const object = (value: unknown) =>
  value && typeof value === "object" && !Array.isArray(value)
    ? (value as Record<string, unknown>)
    : undefined;

function isRootRollout(line: string, cwd: string) {
  const entry = object(JSON.parse(line));
  const payload = object(entry?.payload);
  return (
    entry?.type === "session_meta" &&
    payload?.cwd === cwd &&
    typeof payload.source === "string" &&
    ["cli", "exec", "vscode", "tui"].includes(payload.source)
  );
}

export function codexActivityFromRollout(source: string) {
  let activity: AgentActivity | undefined;
  let turnId: string | undefined;
  for (const line of source.slice(0, source.lastIndexOf("\n") + 1).split("\n")) {
    if (!/"(?:task_started|turn_started|task_complete|turn_complete|turn_aborted)"/.test(line))
      continue;
    try {
      const row = object(JSON.parse(line));
      const event = object(row?.payload);
      if (row?.type !== "event_msg" || !event) continue;
      const id = typeof event.turn_id === "string" ? event.turn_id : undefined;
      if (event.type === "task_started" || event.type === "turn_started") {
        turnId = id;
        activity = "working";
      } else if (!turnId || !id || turnId === id) {
        if (event.type === "task_complete" || event.type === "turn_complete")
          activity = event.error ? "error" : "done";
        if (event.type === "turn_aborted") activity = "done";
      }
    } catch {
      // The first line of a bounded tail can start inside a record.
    }
  }
  return activity;
}

export function codexTitleFromRollout(source: string, cwd: string) {
  let isMainSession = false;
  for (const line of source.slice(0, source.lastIndexOf("\n") + 1).split("\n")) {
    if (!line) continue;
    try {
      const record = object(JSON.parse(line));
      const payload = object(record?.payload);
      if (!isMainSession) {
        if (!isRootRollout(line, cwd)) return undefined;
        isMainSession = true;
        continue;
      }
      if (record?.type !== "event_msg" || !payload) continue;
      if (payload.type === "user_message" && typeof payload.message === "string") {
        const title = titleFromPrompt(payload.message);
        if (title) return title;
      }
      const item = payload.type === "item_completed" ? object(payload.item) : undefined;
      if (item?.type === "UserMessage" && Array.isArray(item.content)) {
        const text = item.content
          .map((part: unknown) => {
            const value = object(part);
            return value?.type === "text" && typeof value.text === "string" ? value.text : "";
          })
          .filter(Boolean)
          .join(" ");
        const title = titleFromPrompt(text);
        if (title) return title;
      }
    } catch {
      return undefined;
    }
  }
  return undefined;
}

export function codexOpenRollouts(output: string, directory: string) {
  const paths = new Map<number, string[]>();
  let pid = 0;
  let writable = false;
  for (const field of output.split("\0")) {
    const value = field.replace(/^\n/, "");
    if (value.startsWith("p")) pid = Number(value.slice(1));
    if (value.startsWith("f")) writable = false;
    if (value.startsWith("a")) writable = value === "aw" || value === "au";
    if (pid && writable && value.startsWith("n")) {
      const path = value.slice(1);
      if (!isAbsolute(path) || !rolloutPath.test(relative(directory, path))) continue;
      const group = paths.get(pid) ?? [];
      group.push(path);
      paths.set(pid, group);
    }
  }
  return paths;
}

async function linuxRollouts(pid: number, directory: string) {
  const descriptors = `/proc/${pid}/fd`;
  const matches = await Promise.all(
    (await readdir(descriptors)).slice(0, 256).map(async (fd) => {
      const path = await readlink(join(descriptors, fd)).catch(() => "");
      if (!isAbsolute(path) || !rolloutPath.test(relative(directory, path))) return "";
      const info = await readFile(`/proc/${pid}/fdinfo/${fd}`, "utf8").catch(() => "");
      const flags = /^flags:\s+([0-7]+)$/m.exec(info)?.[1];
      return flags && (Number.parseInt(flags, 8) & 3) !== 0 ? path : "";
    }),
  );
  return matches.filter(Boolean);
}

export function codexSessionIdFromRolloutPath(path: string): string | undefined {
  const match = /rollout-[\dT-]+-([a-f0-9]{8}(?:-[a-f0-9]{4}){3}-[a-f0-9]{12})\.jsonl$/i.exec(path);
  return match?.[1];
}

export async function readCodexSessions(
  terminals: ReadonlyMap<
    number,
    { cwd: string; writers: ReadonlyArray<number>; wantTitle: boolean }
  >,
) {
  const sessions = new Map<
    number,
    {
      title: string | undefined;
      activity: AgentActivity | undefined;
      nativeSessionId: string | undefined;
    }
  >();
  if (!terminals.size) return sessions;
  try {
    const directory = await realpath(join(homedir(), ".codex", "sessions"));
    const writerPids = new Set([...terminals.values()].flatMap(({ writers }) => writers));
    const paths =
      process.platform === "darwin"
        ? codexOpenRollouts(
            (
              await exec(
                "/usr/sbin/lsof",
                ["-nP", "-w", "-a", "-p", [...writerPids].join(","), "-F0pfan"],
                { timeout: 1000, maxBuffer: 512 * 1024 },
              )
            ).stdout,
            directory,
          )
        : process.platform === "linux"
          ? new Map(
              await Promise.all(
                [...writerPids].map(
                  async (pid) =>
                    [pid, await linuxRollouts(pid, directory).catch(() => [])] as const,
                ),
              ),
            )
          : new Map<number, string[]>();
    await Promise.all(
      [...terminals].map(async ([pid, { cwd, writers, wantTitle }]) => {
        // Concurrent writers (for example, subagents) must never be assigned to the wrong pane.
        const candidates = [...new Set(writers.flatMap((writer) => paths.get(writer) ?? []))];
        if (candidates.length !== 1 || !candidates[0]) return;
        const path = candidates[0];
        if ((await realpath(path)) !== path) return;
        const file = await open(
          path,
          constants.O_RDONLY | constants.O_NOFOLLOW | constants.O_NONBLOCK,
        );
        try {
          const stat = await file.stat();
          if (!stat.isFile() || stat.uid !== process.getuid?.()) return;
          const buffer = Buffer.alloc(Math.min(wantTitle ? readLimit : activityLimit, stat.size));
          const { bytesRead } = await file.read(buffer, 0, buffer.length, 0);
          const head = buffer.toString("utf8", 0, bytesRead);
          const headerEnd = head.indexOf("\n");
          if (headerEnd === -1 || !isRootRollout(head.slice(0, headerEnd), cwd)) return;
          const title = wantTitle ? codexTitleFromRollout(head, cwd) : undefined;
          let tail = head;
          if (stat.size > bytesRead) {
            const latest = Buffer.alloc(activityLimit);
            const result = await file.read(latest, 0, latest.length, stat.size - latest.length);
            tail = latest.toString("utf8", 0, result.bytesRead);
          }
          sessions.set(pid, {
            title,
            activity: codexActivityFromRollout(tail),
            nativeSessionId: codexSessionIdFromRolloutPath(path),
          });
        } finally {
          await file.close();
        }
      }),
    );
  } catch {
    // The agent may have exited or have local session history disabled.
  }
  return sessions;
}
