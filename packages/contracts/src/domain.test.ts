import * as Schema from "effect/Schema";
import { describe, expect, it } from "vite-plus/test";

import {
  HealthResponse,
  SplitLayoutNode,
  TerminalClientFrame,
  TerminalServerFrame,
  TerminalSession,
  computeProjectMetrics,
  formatRatioPercent,
} from "./domain.ts";

describe("domain contracts", () => {
  it("decodes a valid HealthResponse", () => {
    const decode = Schema.decodeUnknownSync(HealthResponse);
    const parsed = decode({
      service: "orbit-server",
      status: "ok",
      version: "0.1.0",
      timestamp: "2026-12-21T10:00:00.000Z",
    });
    expect(parsed.service).toBe("orbit-server");
    expect(parsed.status).toBe("ok");
  });

  it("decodes terminal session, recursive split layout, and WS frames", () => {
    const session = Schema.decodeUnknownSync(TerminalSession)({
      id: "sess-1",
      projectId: "proj-1",
      title: "Claude CLI",
      preset: "claude",
      command: "claude",
      cwd: "/tmp/orbit",
      worktreePath: null,
      branch: "main",
      status: "running",
      exitCode: null,
      linkedTaskId: null,
      createdAt: "2026-12-21T10:00:00.000Z",
      updatedAt: "2026-12-21T10:00:00.000Z",
    });
    expect(session.preset).toBe("claude");

    const layout = Schema.decodeUnknownSync(SplitLayoutNode)({
      type: "split",
      splitId: "split-1",
      direction: "horizontal",
      ratio: 0.5,
      first: { type: "leaf", paneId: "pane-1", sessionId: "sess-1" },
      second: {
        type: "split",
        splitId: "split-2",
        direction: "vertical",
        ratio: 0.5,
        first: { type: "leaf", paneId: "pane-2", sessionId: "sess-2" },
        second: { type: "leaf", paneId: "pane-3", sessionId: "sess-3" },
      },
    });
    expect(layout.type).toBe("split");

    const clientFrame = Schema.decodeUnknownSync(TerminalClientFrame)({
      type: "resize",
      sessionId: "sess-1",
      cols: 120,
      rows: 36,
    });
    expect(clientFrame.type).toBe("resize");

    const serverFrame = Schema.decodeUnknownSync(TerminalServerFrame)({
      type: "output",
      sessionId: "sess-1",
      sequence: 1,
      data: "hello",
    });
    expect(serverFrame.type).toBe("output");
  });

  it("keeps reported progress, completed-task ratio, and readiness ratio separate", () => {
    const metrics = computeProjectMetrics({
      reportedProgress: 70,
      tasks: [
        { status: "done" },
        { status: "in_progress" },
        { status: "done" },
        { status: "todo" },
      ],
      readinessChecks: [
        { status: "verified" },
        { status: "pending" },
        { status: "not_applicable" },
      ],
    });
    expect(metrics.reportedProgress).toBe(70);
    expect(metrics.completedTaskRatio).toBe(0.5);
    expect(metrics.verifiedReadinessRatio).toBe(0.5);
    expect(formatRatioPercent(metrics.completedTaskRatio)).toBe("50%");
  });

  it("returns null (N/A) when denominators are zero", () => {
    const metrics = computeProjectMetrics({
      reportedProgress: 42,
      tasks: [],
      readinessChecks: [{ status: "not_applicable" }],
    });
    expect(metrics.completedTaskRatio).toBeNull();
    expect(metrics.verifiedReadinessRatio).toBeNull();
    expect(formatRatioPercent(metrics.completedTaskRatio)).toBe("N/A");
    expect(formatRatioPercent(metrics.verifiedReadinessRatio)).toBe("N/A");
  });
});
