import { defaultPreferences } from "@orbit/contracts/ade";
import { expect, it } from "vite-plus/test";
import { launchConfig } from "./processes.ts";
import { foregroundAgents } from "./terminal-agents.ts";

it("recognizes foreground agents through launchers and ignores jobs outside Orbit or in the background", () => {
  const processes = `
    100 1 100 104 /bin/zsh
    104 100 104 104 node
    105 104 104 104 /opt/bin/codex
    107 105 107 0 /opt/bin/codex
    106 105 104 104 /opt/bin/agy
    110 1 110 111 /bin/zsh
    111 110 111 111 /Users/test/.local/bin/agy
    112 110 112 111 /opt/bin/claude
    120 1 120 120 /bin/zsh
    124 120 124 120 /opt/bin/codex
    130 1 130 130 /opt/bin/opencode
  `;
  expect([...foregroundAgents(processes, new Set([100, 110, 120]))]).toEqual([
    [100, { agent: "codex", pid: 105, writers: [105, 107] }],
    [110, { agent: "antigravity", pid: 111, writers: [111] }],
  ]);
});

it("launches both agents and resumes via native CLI arguments", () => {
  const id = "00000000-1111-2222-3333-444444444444";
  expect(launchConfig(defaultPreferences, "antigravity")).toEqual({ executable: "agy", args: [] });
  expect(launchConfig(defaultPreferences, "antigravity", null, { id })).toEqual({
    executable: "agy",
    args: ["--conversation", id],
  });
  expect(launchConfig(defaultPreferences, "codex", null, { id })).toEqual({
    executable: "codex",
    args: ["resume", id],
  });
  expect(launchConfig(defaultPreferences, "codex", null, { id: null }).args).toEqual(["resume"]);
});
