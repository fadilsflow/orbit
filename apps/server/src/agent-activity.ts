import type { AgentActivity, TerminalAgent } from "@orbit/contracts/domain";

const applications = new Map<string, TerminalAgent>([
  ["agy", "antigravity"],
  ["antigravity", "antigravity"],
  ["codex", "codex"],
  ["claude", "claude"],
  ["claude-code", "claude"],
  ["opencode", "opencode"],
]);

export const statusQueryReply =
  "\x1b]7501;?:states=idle,working,blocked,done,error:kinds=permission,question,auth\x1b\\";

export function programActivity(body: string, currentAgent?: TerminalAgent) {
  if (Buffer.byteLength(body) > 4087) return;
  if (body === "?") return { type: "query" } as const;
  const fields = new Map<string, string>();
  for (const pair of body.split(":")) {
    const separator = pair.indexOf("=");
    if (separator === -1) continue;
    const key = pair.slice(0, separator);
    if (key === "id") return; // Only the root program can describe the pane.
    if (key === "state" || key === "app") fields.set(key, pair.slice(separator + 1));
  }
  const app = fields.get("app");
  const agent = app ? applications.get(app) : currentAgent;
  if (!agent || (currentAgent && currentAgent !== agent)) return;
  const state = fields.get("state");
  const report = (activity: AgentActivity | null) => ({ type: "report", agent, activity }) as const;
  switch (state) {
    case "working":
      return report("working");
    case "blocked":
      return report("waiting");
    case "done":
      return report("done");
    case "error":
      return report("error");
    case "idle":
      return { type: "idle", agent } as const;
    case "clear":
      return report(null);
  }
}
