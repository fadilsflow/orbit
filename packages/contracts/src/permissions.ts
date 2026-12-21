import type { WorkspaceRole } from "./domain.ts";

export type OrbitPermission =
  | "workspace.manage"
  | "members.manage"
  | "project.create"
  | "project.read"
  | "task.write"
  | "readiness.review"
  | "session.run_own";

const ROLE_PERMISSIONS: Readonly<Record<WorkspaceRole, ReadonlySet<OrbitPermission>>> = {
  Owner: new Set<OrbitPermission>([
    "workspace.manage",
    "members.manage",
    "project.create",
    "project.read",
    "task.write",
    "readiness.review",
    "session.run_own",
  ]),
  Admin: new Set<OrbitPermission>([
    "members.manage",
    "project.create",
    "project.read",
    "task.write",
    "readiness.review",
    "session.run_own",
  ]),
  Manager: new Set<OrbitPermission>(["project.read", "task.write", "readiness.review"]),
  Developer: new Set<OrbitPermission>(["project.read", "task.write", "session.run_own"]),
  Viewer: new Set<OrbitPermission>(["project.read"]),
};

export function hasPermission(role: WorkspaceRole | null | undefined, permission: string): boolean {
  if (!role || !Object.hasOwn(ROLE_PERMISSIONS, role)) return false;
  const granted = ROLE_PERMISSIONS[role];
  if (!granted) return false;
  return granted.has(permission as OrbitPermission);
}
