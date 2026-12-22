import { mkdtemp, realpath, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { expect, it } from "vite-plus/test";
import type { LocalSession } from "@orbit/contracts/ade";
import type { TerminalServerFrame } from "@orbit/contracts/domain";
import { defaultPreferences } from "@orbit/contracts/ade";
import { openLocalStore } from "./storage.ts";
import { createTerminalManager } from "./terminals.ts";

it.skipIf(process.platform === "win32")(
  "streams and resizes a real PTY, replays history, and stops its child process group",
  async () => {
    const dir = await realpath(await mkdtemp(join(tmpdir(), "orbit-pty-")));
    const db = join(dir, "test.sqlite");
    const store = openLocalStore(db);
    const terminals = createTerminalManager(store, 4170, false);
    try {
      const now = new Date().toISOString();
      store.upsertProject({ id: "p", name: "Fixture", repoPath: dir, createdAt: now });
      store.setPreferences({
        ...defaultPreferences,
        presets: { ...defaultPreferences.presets, shell: { executable: "/bin/sh", args: [] } },
      });
      const session: LocalSession = {
        id: "s",
        projectId: "p",
        title: "Shell",
        preset: "shell",
        command: null,
        cwd: dir,
        worktreePath: null,
        branch: null,
        status: "idle",
        exitCode: null,
        linkedTaskId: null,
        createdAt: now,
        updatedAt: now,
        pinned: false,
        position: 0,
        notes: "",
        nextAction: "",
        error: null,
        revision: 0,
      };
      store.upsertSession(session);
      expect((await terminals.spawn(session))?.status).toBe("running");
      const frames: TerminalServerFrame[] = [];
      const send = (frame: TerminalServerFrame) => {
        frames.push(frame);
        if (frame.type === "snapshot" || frame.type === "output") {
          queueMicrotask(() =>
            terminals.frame(send, { type: "ack", sessionId: "s", sequence: frame.sequence }),
          );
        }
      };
      const content = () =>
        frames
          .flatMap((frame) =>
            frame.type === "output" || frame.type === "snapshot" ? [frame.data] : [],
          )
          .join("");
      terminals.frame(send, { type: "attach", sessionId: "s" });
      const agentEvents: TerminalServerFrame[] = [];
      terminals.subscribeActivity((frame) => agentEvents.push(frame));
      terminals.frame(send, {
        type: "input",
        sessionId: "s",
        data: "printf '\\033]75'; sleep .1; printf '01;state=working:app=antigravity\\007'; printf '\\033]7501;state=done:id=child:app=antigravity\\007'\r",
      });
      await expect.poll(() => terminals.activity("s")).toBe("working");
      expect(agentEvents).toEqual([
        { type: "agent-activity", sessionId: "s", agent: "antigravity", activity: "working" },
      ]);
      terminals.frame(send, {
        type: "input",
        sessionId: "s",
        data: "printf '\\033]7501;state=done:app=antigravity\\033\\134'\r",
      });
      await expect.poll(() => terminals.activity("s")).toBe("done");
      terminals.frame(send, { type: "resize", sessionId: "s", rows: 29, cols: 95 });
      terminals.frame(send, {
        type: "input",
        sessionId: "s",
        data: "stty size; printf 'ORBIT_%s\\n' PTY; sleep 40 & printf 'child=%s\\n' $!\r",
      });
      await expect.poll(content).toContain("29 95");
      expect(frames).toEqual(
        expect.arrayContaining([expect.objectContaining({ type: "geometry", cols: 95, rows: 29 })]),
      );
      await expect.poll(content).toContain("ORBIT_PTY");
      const getChild = () => Number(/child=(\d+)/.exec(content())?.[1] ?? 0);
      await expect.poll(getChild).toBeGreaterThan(1);
      const child = getChild();
      terminals.frame(send, { type: "detach", sessionId: "s" });
      frames.length = 0;
      terminals.frame(send, { type: "attach", sessionId: "s" });
      await expect.poll(content).toContain("ORBIT_PTY");
      expect(frames[0]).toMatchObject({ type: "snapshot", size: { cols: 95, rows: 29 } });
      terminals.frame(send, { type: "detach", sessionId: "s" });
      const slow: TerminalServerFrame[] = [];
      const receive = (frame: TerminalServerFrame) => {
        slow.push(frame);
      };
      terminals.frame(receive, { type: "attach", sessionId: "s" });
      const snapshot = slow.find((frame) => frame.type === "snapshot");
      if (snapshot?.type !== "snapshot") throw new Error("Expected terminal snapshot");
      terminals.frame(receive, { type: "ack", sessionId: "s", sequence: snapshot.sequence });
      terminals.frame(receive, {
        type: "input",
        sessionId: "s",
        data: 'awk \'BEGIN {for(i=0;i<14000;i++) print "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"; print "TAIL_" "FLOW"}\'\r',
      });
      const outputs = () => slow.filter((frame) => frame.type === "output");
      await expect.poll(() => outputs().length).toBe(8);
      // Let the producer continue with a full acknowledgement window. The viewer must catch up from a bounded snapshot.
      await expect
        .poll(() => store.getSnapshot("s")?.data, { timeout: 3500 })
        .toContain("TAIL_FLOW");
      expect(outputs()).toHaveLength(8);
      expect(outputs().every((frame) => Buffer.byteLength(frame.data) <= 64 * 1024)).toBe(true);
      const last = outputs().at(-1);
      if (!last) throw new Error("Expected terminal output");
      terminals.frame(receive, { type: "ack", sessionId: "s", sequence: last.sequence });
      await expect
        .poll(() => slow.at(-1))
        .toMatchObject({
          type: "snapshot",
          truncated: true,
          data: expect.stringContaining("TAIL_FLOW"),
        });
      await terminals.stop("s");
      expect(store.getSession("s")?.status).toBe("exited");
      expect(store.getSnapshot("s")?.data).toContain("TAIL_FLOW");
      await expect
        .poll(
          () => {
            try {
              process.kill(child, 0);
              return "running";
            } catch (cause) {
              return (cause as NodeJS.ErrnoException).code;
            }
          },
          { timeout: 2500 },
        )
        .toBe("ESRCH");
    } finally {
      await terminals.close();
      store.close();
      await rm(dir, { recursive: true, force: true });
    }
  },
  8000,
);
