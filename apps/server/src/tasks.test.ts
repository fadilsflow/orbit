import * as NodeFs from "node:fs";
import * as NodeOs from "node:os";
import * as NodePath from "node:path";
import { DatabaseSync } from "node:sqlite";
import { defaultPreferences } from "@orbit/contracts/ade";
import { describe, expect, it } from "vite-plus/test";
import { codexSessionIdFromRolloutPath } from "./codex-prompt.ts";
import { launchConfig } from "./processes.ts";
import { promptHookEvent } from "./prompt-title.ts";
import { openLocalStore } from "./storage.ts";
import { createTaskService } from "./tasks.ts";
import { createTerminalManager } from "./terminals.ts";
import { createWorkspace } from "./workspace.ts";

function makeTempEnv() {
  const dir = NodeFs.mkdtempSync(NodePath.join(NodeOs.tmpdir(), "orbit-tasks-test-"));
  const repo = NodePath.join(dir, "repo");
  NodeFs.mkdirSync(repo);
  const store = openLocalStore(NodePath.join(dir, "local.sqlite"));
  const terminals = createTerminalManager(store, 0, false);
  const workspace = createWorkspace(store, terminals, dir);
  const tasks = createTaskService(store, workspace, terminals);
  return {
    dir,
    repo,
    store,
    terminals,
    workspace,
    tasks,
    cleanup: async () => {
      await terminals.close();
      store.close();
      NodeFs.rmSync(dir, { recursive: true, force: true });
    },
  };
}

describe("Provider launch configs and native ID capture", () => {
  it("builds verified provider-specific resume and initial prompt arguments", () => {
    const id = "11111111-2222-3333-4444-555555555555";
    expect(
      launchConfig(defaultPreferences, "codex", null, undefined, { initialPrompt: "Fix bug" }),
    ).toEqual({ executable: "codex", args: ["Fix bug"] });
    expect(launchConfig(defaultPreferences, "codex", null, { id })).toEqual({
      executable: "codex",
      args: ["resume", id],
    });
    expect(
      launchConfig(defaultPreferences, "claude", null, undefined, {
        initialPrompt: "Plan work",
        assignedSessionId: id,
      }),
    ).toEqual({ executable: "claude", args: ["--session-id", id, "Plan work"] });
    expect(launchConfig(defaultPreferences, "claude", null, { id })).toEqual({
      executable: "claude",
      args: ["--resume", id],
    });
    expect(
      launchConfig(defaultPreferences, "antigravity", null, undefined, {
        initialPrompt: "Review PR",
      }),
    ).toEqual({ executable: "agy", args: ["--prompt-interactive", "Review PR"] });
    expect(launchConfig(defaultPreferences, "antigravity", null, { id })).toEqual({
      executable: "agy",
      args: ["--conversation", id],
    });
    expect(
      launchConfig(defaultPreferences, "opencode", null, undefined, {
        initialPrompt: "Add tests",
      }),
    ).toEqual({ executable: "opencode", args: ["--prompt", "Add tests"] });
    expect(launchConfig(defaultPreferences, "opencode", null, { id: "ses_abc12345" })).toEqual({
      executable: "opencode",
      args: ["--session", "ses_abc12345"],
    });
  });

  it("extracts native session IDs from Codex rollout paths and provider hooks", () => {
    const uuid = "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee";
    expect(
      codexSessionIdFromRolloutPath(
        `/Users/test/.codex/sessions/2026/12/22/rollout-2026-12-22T10-00-00-${uuid}.jsonl`,
      ),
    ).toBe(uuid);
    expect(
      promptHookEvent({ hook_event_name: "UserPromptSubmit", prompt: "hi", session_id: uuid }),
    ).toMatchObject({ nativeSessionId: uuid });
    expect(
      promptHookEvent({ conversationId: uuid, lastUserInput: "hello" }, true, "PreInvocation"),
    ).toMatchObject({ nativeSessionId: uuid });
  });
});

describe("SQLite migration v10 (additive)", () => {
  it("backfills agent session fields and preserves existing workspace records", () => {
    const dir = NodeFs.mkdtempSync(NodePath.join(NodeOs.tmpdir(), "orbit-v10-mig-"));
    const dbPath = NodePath.join(dir, "local.sqlite");
    const resumeId = "22222222-3333-4444-5555-666666666666";
    try {
      const store1 = openLocalStore(dbPath);
      store1.upsertProject({
        id: "p1",
        name: "Orbit",
        repoPath: "/tmp/orbit",
        createdAt: "2026-12-21T00:00:00.000Z",
      });
      store1.upsertSession({
        id: "s-agent",
        projectId: "p1",
        title: "Codex work",
        preset: "codex",
        command: null,
        cwd: "/tmp/orbit",
        worktreePath: null,
        branch: "main",
        status: "exited",
        exitCode: 0,
        linkedTaskId: null,
        createdAt: "2026-12-21T00:00:00.000Z",
        updatedAt: "2026-12-21T01:00:00.000Z",
        resume: { id: resumeId },
      });
      store1.upsertSession({
        id: "s-shell",
        projectId: "p1",
        title: "Shell",
        preset: "shell",
        command: null,
        cwd: "/tmp/orbit",
        worktreePath: null,
        branch: "main",
        status: "exited",
        exitCode: 0,
        linkedTaskId: null,
        createdAt: "2026-12-21T00:00:00.000Z",
        updatedAt: "2026-12-21T01:00:00.000Z",
      });
      store1.close();

      // Downgrade DB back to v9 to verify migration 10 runs cleanly on real legacy rows.
      const legacy = new DatabaseSync(dbPath);
      legacy.exec(`
        DELETE FROM schema_migrations WHERE version >= 10;
        DROP TABLE task_activity;
        DROP TABLE task_notes;
        DROP TABLE task_checklist_items;
        DROP TABLE tasks;
        DROP TABLE task_workflow_states;
        DROP TABLE task_counters;
        DROP INDEX idx_terminal_sessions_linked_task;
        DROP INDEX idx_terminal_sessions_archived;
        ALTER TABLE terminal_sessions DROP COLUMN is_agent_session;
        ALTER TABLE terminal_sessions DROP COLUMN archived;
        ALTER TABLE terminal_sessions DROP COLUMN last_used_at;
        ALTER TABLE terminal_sessions DROP COLUMN native_session_id;
        ALTER TABLE terminal_sessions DROP COLUMN native_session_source;
      `);
      legacy.close();

      const upgraded = openLocalStore(dbPath);
      try {
        expect(upgraded.getSession("s-agent")).toMatchObject({
          isAgentSession: true,
          archived: false,
          nativeSessionId: resumeId,
          nativeSessionSource: "manual",
          lastUsedAt: "2026-12-21T01:00:00.000Z",
        });
        expect(upgraded.getSession("s-shell")).toMatchObject({
          isAgentSession: false,
          archived: false,
          nativeSessionId: null,
        });
        expect(upgraded.listWorkflowStates().map((s) => s.name)).toEqual([
          "Backlog",
          "Todo",
          "In progress",
          "Review",
          "Done",
        ]);
      } finally {
        upgraded.close();
      }
    } finally {
      NodeFs.rmSync(dir, { recursive: true, force: true });
    }
  });
});

describe("Tasks and Agent Session lifecycle", () => {
  it("enforces agent-only linking, multi-provider links, custom states, and preserves sessions on task delete", async () => {
    const env = makeTempEnv();
    try {
      const project = await env.workspace.createProject({ name: "Orbit", repoPath: env.repo });
      const created = env.tasks.create({
        projectId: project.id,
        title: "Build Tasks workspace",
        description: "Match v6 prototype",
        priority: "High",
        assignee: "Fadil",
        label: "enhancement",
      });
      expect(created.id).toBe("ORB-1");
      expect(created.activity).toHaveLength(1);

      const state = env.tasks.addState({ name: "QA Review", color: "#3794ff" });
      expect(state.name).toBe("QA Review");
      expect(() => env.tasks.addState({ name: "qa review" })).toThrow(/already exists/i);
      expect(() => env.tasks.addState({ name: "Bad/Name!" })).toThrow();

      // Edit workflow state name, color, and icon (migrates existing tasks referencing it).
      env.tasks.update(created.id, { status: "QA Review" });
      const editedState = env.tasks.updateState(state.id, {
        name: "In QA",
        color: "#16a34a",
        symbol: "circle-half",
      });
      expect(editedState).toMatchObject({
        name: "In QA",
        color: "#16a34a",
        symbol: "circle-half",
      });
      expect(env.tasks.get(created.id).status).toBe("In QA");

      // Reorder workflow states cleanly.
      const beforeIds = env.store.listWorkflowStates().map((s) => s.id);
      const swapped = [beforeIds[1]!, beforeIds[0]!, ...beforeIds.slice(2)];
      const reordered = env.tasks.reorderStates(swapped);
      expect(reordered.states.map((s) => s.id)).toEqual(swapped);

      // Delete workflow state safely migrates tasks to the first remaining state.
      const deletedState = env.tasks.deleteState(state.id);
      expect(deletedState.movedCount).toBe(1);
      expect(deletedState.movedTo).toBe(reordered.states[0]!.name);
      expect(env.tasks.get(created.id).status).toBe(deletedState.movedTo);

      const updated = env.tasks.update(created.id, {
        status: "Todo",
        blocked: true,
        blockReason: "Waiting on spec",
        nextAction: "Verify keyboard nav",
      });
      expect(updated.status).toBe("Todo");
      expect(updated.blocked).toBe(true);
      expect(updated.activity.length).toBeGreaterThanOrEqual(3);

      const withCheck = env.tasks.addCheck(created.id, "Check filters");
      expect(withCheck.checks).toHaveLength(1);
      const toggled = env.tasks.updateCheck(created.id, withCheck.checks[0]!.id, { done: true });
      expect(toggled.checks[0]!.done).toBe(true);
      const withNote = env.tasks.addNote(created.id, "Looks solid");
      expect(withNote.notes).toHaveLength(1);

      // Generic shell cannot be linked to a task.
      env.store.upsertSession({
        id: "shell-1",
        projectId: project.id,
        title: "Shell 0",
        preset: "shell",
        command: null,
        cwd: project.repoPath,
        worktreePath: null,
        branch: "main",
        status: "exited",
        exitCode: 0,
        linkedTaskId: null,
        createdAt: new Date().toISOString(),
        updatedAt: new Date().toISOString(),
      });
      expect(() => env.tasks.linkSession(created.id, "shell-1")).toThrow(/Only Agent Sessions/i);

      // Multiple independent Agent Sessions across providers can link to the same task.
      for (const [id, preset, nativeSessionId] of [
        ["agent-codex", "codex", "11111111-1111-1111-1111-111111111111"],
        ["agent-claude", "claude", null],
      ] as const) {
        env.store.upsertSession({
          id,
          projectId: project.id,
          title: preset,
          preset,
          command: null,
          cwd: project.repoPath,
          worktreePath: null,
          branch: "main",
          status: "exited",
          exitCode: 0,
          linkedTaskId: null,
          nativeSessionId,
          createdAt: new Date().toISOString(),
          updatedAt: new Date().toISOString(),
        });
        env.tasks.linkSession(created.id, id);
      }

      // Exact resume fails closed when nativeSessionId is missing.
      await expect(env.workspace.resumeSession("agent-claude", {})).rejects.toThrow(
        /No native session ID/i,
      );

      // Archiving preserves record and nativeSessionId.
      const archived = env.workspace.archiveSession("agent-codex", true);
      expect(archived.archived).toBe(true);
      expect(archived.nativeSessionId).toBe("11111111-1111-1111-1111-111111111111");
      expect(() => env.tasks.linkSession(created.id, "agent-codex")).toThrow(/archived/i);

      // Deleting task unlinks sessions instead of deleting them.
      env.tasks.remove(created.id);
      expect(env.store.getSession("agent-codex")?.linkedTaskId).toBeNull();
      expect(env.store.getSession("agent-claude")?.linkedTaskId).toBeNull();

      // Creating a task from an existing standalone Agent Session links both cleanly.
      const standalone = env.store.getSession("agent-claude")!;
      const fromSession = env.tasks.createTaskFromSession(standalone.id, {
        title: "Follow-up task",
      });
      expect(fromSession.task.id).toBe("ORB-2");
      expect(fromSession.session.linkedTaskId).toBe("ORB-2");
    } finally {
      await env.cleanup();
    }
  });
});
