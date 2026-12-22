import { NodeWS } from "@effect/platform-node";
import { execFileSync, spawn } from "node:child_process";
import { once } from "node:events";
import { mkdtemp, mkdir, realpath, rm } from "node:fs/promises";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, it } from "vite-plus/test";

it("serves the live Effect runtime and rejects invalid origins, unregistered paths, and malformed WS frames", async () => {
  const allocation = createServer().listen(0, "127.0.0.1");
  await once(allocation, "listening");
  const address = allocation.address();
  if (!address || typeof address === "string") throw new Error("No test port");
  const { port } = address;
  await new Promise<void>((resolve) => {
    allocation.close(() => resolve());
  });
  const root = await realpath(await mkdtemp(join(tmpdir(), "orbit-http-")));
  const projectPath = join(root, "project");
  const outside = join(root, "outside");
  const origin = `http://127.0.0.1:${port}`;
  await mkdir(projectPath);
  await mkdir(outside);
  execFileSync("git", ["init", "-qb", "main", projectPath]);
  execFileSync("git", [
    "-C",
    projectPath,
    "-c",
    "user.name=Orbit",
    "-c",
    "user.email=orbit@example.invalid",
    "commit",
    "--allow-empty",
    "-qm",
    "test fixture",
  ]);
  const child = spawn(process.execPath, [new URL("./main.ts", import.meta.url).pathname], {
    env: {
      ...process.env,
      ORBIT_HOME: join(root, "data"),
      HOME: root,
      USERPROFILE: root,
      ORBIT_SERVER_PORT: String(port),
      ...(process.platform === "win32" ? {} : { SHELL: "/bin/sh" }),
    },
  });
  let log = "";
  child.stdout.on("data", (chunk: Buffer) => {
    log += chunk.toString();
  });
  child.stderr.on("data", (chunk: Buffer) => {
    log += chunk.toString();
  });
  const exited = once(child, "exit");
  const send = (path: string, data: unknown, requestOrigin?: string) =>
    fetch(origin + path, {
      method: "POST",
      headers: {
        "content-type": "application/json",
        ...(requestOrigin ? { origin: requestOrigin } : {}),
      },
      body: JSON.stringify(data),
    });
  let socket: NodeWS.WebSocket | undefined;
  try {
    await expect.poll(() => log).toContain("Listening on");
    const health = await fetch(origin + "/api/health");
    expect(health.status).toBe(200);
    const disallowed = await send(
      "/api/projects",
      { name: "External", repoPath: outside },
      "https://example.invalid",
    );
    expect(disallowed.status).toBe(403);
    expect((await send("/api/projects", { repoPath: true })).status).toBe(400);
    const registered = await send(
      "/api/projects",
      { name: "Project", repoPath: projectPath },
      origin,
    );
    expect(registered.status).toBe(200);
    const project = (await registered.json()) as { id: string };
    const editProject = (data: unknown) =>
      fetch(origin + "/api/projects/" + project.id, {
        method: "PATCH",
        headers: { origin, "content-type": "application/json" },
        body: JSON.stringify(data),
      });
    for (const appearance of [
      { kind: "icon", value: "rocket" },
      { kind: "emoji", value: "👩🏽‍💻" },
      { kind: "github", value: "github" },
      { kind: "letters", value: "ADE" },
    ]) {
      const edited = await editProject({ name: "Edited project", appearance });
      expect(edited.status).toBe(200);
      expect(await edited.json()).toMatchObject({ name: "Edited project", appearance });
    }
    expect(
      (await editProject({ appearance: { kind: "github", value: "https://example.invalid" } }))
        .status,
    ).toBe(400);

    const denied = await send(
      "/api/sessions",
      { projectId: project.id, preset: "shell", worktreePath: outside },
      origin,
    );
    expect(denied.status).toBe(403);
    const launched = await send(
      "/api/sessions",
      { projectId: project.id, preset: "shell" },
      origin,
    );
    expect(launched.status).toBe(200);
    const session = (await launched.json()) as { id: string; status: string };
    expect(session.status).toBe("running");
    const tree = await send(
      `/api/projects/${project.id}/worktrees`,
      { name: "layout-test" },
      origin,
    );
    expect(tree.status).toBe(200);
    const checkout = (await tree.json()) as { path: string };
    const layoutPath = `/api/projects/${project.id}/layout`;
    const layout = {
      root: { type: "leaf", paneId: "pane", sessionId: session.id },
      focus: "pane",
    };
    const saveLayout = (path: string) =>
      fetch(origin + path, {
        method: "PUT",
        headers: { origin, "content-type": "application/json" },
        body: JSON.stringify(layout),
      });
    expect((await saveLayout(layoutPath)).status).toBe(200);
    expect(
      (await saveLayout(layoutPath + "?path=" + encodeURIComponent(checkout.path))).status,
    ).toBe(403);
    expect((await fetch(origin + layoutPath + "?path=" + encodeURIComponent(outside))).status).toBe(
      403,
    );
    expect(
      (
        await send(
          "/api/sessions",
          {
            projectId: project.id,
            preset: "antigravity",
            resume: { id: "--continue" },
          },
          origin,
        )
      ).status,
    ).toBe(400);

    // Verify Tasks + provider capabilities + agent-only linking over live HTTP.
    const providersRes = await fetch(origin + "/api/providers");
    expect(providersRes.status).toBe(200);
    const providersJson = (await providersRes.json()) as {
      providers: Array<{ provider: string; supportsExactResume: boolean }>;
    };
    expect(providersJson.providers.map((p) => p.provider)).toEqual(
      expect.arrayContaining(["codex", "claude", "antigravity", "opencode"]),
    );
    const createdTaskRes = await send(
      "/api/tasks",
      {
        projectId: project.id,
        title: "Verify HTTP task workflow",
        description: "End-to-end persistence check",
        priority: "High",
      },
      origin,
    );
    expect(createdTaskRes.status).toBe(200);
    const createdTask = (await createdTaskRes.json()) as { id: string; status: string };
    expect(createdTask.id).toBe("ORB-1");
    // Generic shell session must be rejected from task linking.
    expect(
      (await send(`/api/tasks/${createdTask.id}/sessions/link`, { sessionId: session.id }, origin))
        .status,
    ).toBe(400);
    // Live session cannot be archived before stopping.
    expect(
      (await send(`/api/sessions/${session.id}/archive`, { archived: true }, origin)).status,
    ).toBe(409);
    const taskCheckRes = await send(
      `/api/tasks/${createdTask.id}/checks`,
      { text: "Verify server persistence" },
      origin,
    );
    expect(taskCheckRes.status).toBe(200);
    expect((await taskCheckRes.json()).checks).toHaveLength(1);
    const taskNoteRes = await send(
      `/api/tasks/${createdTask.id}/notes`,
      { text: "Checked via HTTP" },
      origin,
    );
    expect(taskNoteRes.status).toBe(200);
    expect((await taskNoteRes.json()).notes).toHaveLength(1);
    const stateRes = await send(
      "/api/tasks/states",
      { name: "Verification", color: "#3794ff" },
      origin,
    );
    expect(stateRes.status).toBe(200);
    const listTasks = (await (await fetch(origin + "/api/tasks")).json()) as {
      tasks: Array<{ id: string }>;
      states: Array<{ name: string }>;
    };
    expect(listTasks.tasks.some((t) => t.id === createdTask.id)).toBe(true);
    expect(listTasks.states.some((s) => s.name === "Verification")).toBe(true);

    const other = await send("/api/projects", { name: "Other project", repoPath: outside }, origin);
    const otherProject = (await other.json()) as { id: string };
    const deniedInheritance = await send(
      "/api/sessions",
      {
        projectId: otherProject.id,
        preset: "shell",
        inheritFromSessionId: session.id,
      },
      origin,
    );
    expect(deniedInheritance.status).toBe(403);

    const state = (await (await fetch(origin + "/api/state")).json()) as {
      promptHookCommand: string;
    };
    expect(
      (
        await send(
          "/api/hooks/prompt-title",
          { sessionId: session.id, token: "wrong", provider: "antigravity", activity: "working" },
          origin,
        )
      ).status,
    ).toBe(403);
    const ws = new NodeWS.WebSocket(origin.replace("http:", "ws:") + "/api/ws/terminals", {
      origin,
    });
    socket = ws;
    const frames: string[] = [];
    ws.addEventListener("message", (event) => {
      if (typeof event.data === "string") frames.push(event.data);
    });
    await once(ws, "open");
    ws.send(JSON.stringify({ type: "attach", sessionId: session.id }));
    await expect.poll(() => frames.some((value) => value.includes('"type":"snapshot"'))).toBe(true);
    if (process.platform !== "win32") {
      const input = (data: string) =>
        ws.send(JSON.stringify({ type: "input", sessionId: session.id, data }));
      const hook = (prompt: string, suffix = "") =>
        input(
          "printf '%s\\n' '" +
            JSON.stringify({ hook_event_name: "UserPromptSubmit", prompt }) +
            "' | " +
            state.promptHookCommand +
            suffix +
            "\r",
        );
      hook("Refine the project icon picker");
      await expect
        .poll(() =>
          frames.some((value) => value.includes('"title":"Refine the project icon picker"')),
        )
        .toBe(true);
      const renamed = await fetch(origin + "/api/sessions/" + session.id, {
        method: "PATCH",
        headers: { origin, "content-type": "application/json" },
        body: JSON.stringify({ title: "Manual title" }),
      });
      expect(renamed.status).toBe(200);
      hook("This prompt must preserve the manual title", "; printf 'ORBIT_%s\\n' HOOK_DONE");
      await expect.poll(() => frames.some((frame) => frame.includes("ORBIT_HOOK_DONE"))).toBe(true);
      await expect
        .poll(async () => {
          const sessions = await (await fetch(origin + "/api/sessions")).json();
          return sessions.find((item: { id: string }) => item.id === session.id)?.title;
        })
        .toBe("Manual title");
      input("\x04");
      await expect
        .poll(() => frames.some((value) => value.includes('"closePane":true')))
        .toBe(true);
      expect(await (await fetch(origin + layoutPath)).json()).toEqual({ root: null, focus: null });
      expect(await (await fetch(origin + "/api/sessions")).json()).toEqual(
        expect.arrayContaining([
          expect.objectContaining({ id: session.id, status: "exited", title: "Manual title" }),
        ]),
      );
    }
    ws.send(JSON.stringify({ type: "resize", sessionId: session.id, cols: "invalid", rows: 25 }));
    await expect.poll(() => frames.some((value) => value.includes("invalid_frame"))).toBe(true);
    await expect.poll(() => ws.readyState).toBe(NodeWS.WebSocket.CLOSED);
  } finally {
    socket?.terminate();
    child.kill("SIGTERM");
    await exited;
    await rm(root, { recursive: true, force: true });
  }
}, 12000);
