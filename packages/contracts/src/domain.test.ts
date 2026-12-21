import { describe, expect, it } from "vite-plus/test";
import * as Schema from "effect/Schema";

import { HealthResponse, computeProjectMetrics, formatRatioPercent } from "./domain.ts";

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
