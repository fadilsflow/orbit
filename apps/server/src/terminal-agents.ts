import type { TerminalAgent } from "@orbit/contracts/ade";
import { execFile } from "node:child_process";
import { basename } from "node:path";
import { promisify } from "node:util";

const exec = promisify(execFile);
const agents = new Map<string, TerminalAgent>([
  ["agy", "antigravity"],
  ["antigravity", "antigravity"],
  ["codex", "codex"],
  ["claude", "claude"],
  ["opencode", "opencode"],
]);

type ForegroundAgent = { agent: TerminalAgent; pid: number; writers: ReadonlyArray<number> };

export function foregroundAgents(table: string, terminals: ReadonlySet<number>) {
  const processes = new Map<number, { parent: number; group: number; foreground: number }>();
  const candidates: { pid: number; agent: TerminalAgent }[] = [];
  for (const line of table.split("\n")) {
    const match = /^(\d+)\s+(\d+)\s+(\d+)\s+(-?\d+)\s+(.+)$/.exec(line.trim());
    if (!match) continue;
    const pid = Number(match[1]);
    processes.set(pid, {
      parent: Number(match[2]),
      group: Number(match[3]),
      foreground: Number(match[4]),
    });
    const agent = agents.get(basename(match[5] ?? ""));
    if (agent) candidates.push({ pid, agent });
  }
  const found = new Map<number, Omit<ForegroundAgent, "writers"> & { depth: number }>();
  for (const { pid, agent } of candidates) {
    const process = processes.get(pid);
    if (!process || process.group !== process.foreground) continue;
    let ancestor = pid;
    // The nearest executable to the PTY wins if an agent runs another agent as a subprocess.
    for (let depth = 0; ancestor > 1 && depth < 64; depth++) {
      if (terminals.has(ancestor)) {
        const prior = found.get(ancestor);
        if (!prior || depth < prior.depth) found.set(ancestor, { agent, pid, depth });
        break;
      }
      ancestor = processes.get(ancestor)?.parent ?? 0;
    }
  }
  return new Map(
    [...found].map(([terminal, { agent, pid }]) => {
      // Codex can record its own rollout in a detached child of its foreground client.
      const writers =
        agent === "codex"
          ? candidates
              .filter((candidate) => {
                if (candidate.agent !== "codex") return false;
                let cursor = candidate.pid;
                for (let depth = 0; cursor > 1 && depth < 64; depth++) {
                  if (cursor === pid) return true;
                  cursor = processes.get(cursor)?.parent ?? 0;
                }
                return false;
              })
              .slice(0, 8)
              .map((candidate) => candidate.pid)
          : [pid];
      return [terminal, { agent, pid, writers }];
    }),
  );
}

export async function inspectTerminalAgents(terminals: ReadonlySet<number>) {
  if (!terminals.size || !["darwin", "linux"].includes(process.platform))
    return new Map<number, ForegroundAgent>();
  // Process names only. Never collect arguments, terminal output, or provider conversation data.
  const { stdout } = await exec("/bin/ps", ["-axo", "pid=,ppid=,pgid=,tpgid=,comm="], {
    timeout: 1200,
    maxBuffer: 1024 * 1024,
  });
  return foregroundAgents(stdout, terminals);
}
