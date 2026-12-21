import { describe, expect, it } from "vite-plus/test";

import { hasPermission } from "./permissions.ts";

describe("RBAC permissions (fail closed)", () => {
  it("denies missing role and unknown permissions", () => {
    expect(hasPermission(undefined, "project.read")).toBe(false);
    expect(hasPermission(null, "workspace.manage")).toBe(false);
    expect(hasPermission("Owner", "unknown.action")).toBe(false);
  });

  it("enforces workspace role boundaries", () => {
    expect(hasPermission("Owner", "workspace.manage")).toBe(true);
    expect(hasPermission("Admin", "workspace.manage")).toBe(false);
    expect(hasPermission("Admin", "members.manage")).toBe(true);
    expect(hasPermission("Manager", "readiness.review")).toBe(true);
    expect(hasPermission("Manager", "session.run_own")).toBe(false);
    expect(hasPermission("Developer", "session.run_own")).toBe(true);
    expect(hasPermission("Developer", "readiness.review")).toBe(false);
    expect(hasPermission("Viewer", "project.read")).toBe(true);
    expect(hasPermission("Viewer", "task.write")).toBe(false);
  });
});

it("denies inherited names as unknown roles", () => {
  expect(hasPermission("constructor" as Parameters<typeof hasPermission>[0], "project.read")).toBe(
    false,
  );
});
