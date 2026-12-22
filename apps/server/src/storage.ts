import { mkdirSync, chmodSync, lstatSync } from "node:fs";
import { dirname } from "node:path";
import { DatabaseSync } from "node:sqlite";
import {
  defaultPreferences,
  type Layout,
  type LocalProject,
  type LocalSession,
  type Preferences,
  type ProjectAppearance,
  type QuickCommand,
  type Worktree,
} from "@orbit/contracts/ade";
import {
  defaultWorkflowStates,
  type LocalTask,
  type TaskActivity,
  type TaskChecklistItem,
  type TaskNote,
  type TaskPriority,
  type WorkflowState,
} from "@orbit/contracts/tasks";
import type { TerminalSession } from "@orbit/contracts/domain";
import { panes, removeTerminalSessions, terminalTabs } from "@orbit/contracts/layout";
import { migrateShortcuts } from "@orbit/contracts/shortcuts";

import { presetLabels } from "@orbit/contracts/ade";

const migrations = [
  `
    CREATE TABLE IF NOT EXISTS projects (
      id TEXT PRIMARY KEY, name TEXT NOT NULL, repo_path TEXT NOT NULL, created_at TEXT NOT NULL
    );
    CREATE TABLE IF NOT EXISTS terminal_sessions (
      id TEXT PRIMARY KEY, project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
      title TEXT NOT NULL, preset TEXT NOT NULL, command TEXT, cwd TEXT NOT NULL, worktree_path TEXT,
      branch TEXT, status TEXT NOT NULL, exit_code INTEGER, linked_task_id TEXT,
      created_at TEXT NOT NULL, updated_at TEXT NOT NULL
    );
    CREATE INDEX IF NOT EXISTS idx_terminal_sessions_project_updated ON terminal_sessions(project_id, updated_at DESC);
  `,
  `
    ALTER TABLE projects ADD COLUMN pinned INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE projects ADD COLUMN archived INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE projects ADD COLUMN position REAL NOT NULL DEFAULT 0;
    ALTER TABLE terminal_sessions ADD COLUMN pinned INTEGER NOT NULL DEFAULT 0;
    ALTER TABLE terminal_sessions ADD COLUMN position REAL NOT NULL DEFAULT 0;
    ALTER TABLE terminal_sessions ADD COLUMN notes TEXT NOT NULL DEFAULT '';
    ALTER TABLE terminal_sessions ADD COLUMN next_action TEXT NOT NULL DEFAULT '';
    ALTER TABLE terminal_sessions ADD COLUMN error TEXT;
    ALTER TABLE terminal_sessions ADD COLUMN revision INTEGER NOT NULL DEFAULT 0;
    CREATE TABLE terminal_layouts (
      project_id TEXT PRIMARY KEY REFERENCES projects(id) ON DELETE CASCADE, data TEXT NOT NULL
    );
    CREATE TABLE terminal_snapshots (
      session_id TEXT PRIMARY KEY REFERENCES terminal_sessions(id) ON DELETE CASCADE,
      sequence INTEGER NOT NULL, data TEXT NOT NULL, truncated INTEGER NOT NULL
    );
    CREATE TABLE quick_commands (
      id TEXT PRIMARY KEY, project_id TEXT REFERENCES projects(id) ON DELETE CASCADE,
      label TEXT NOT NULL, command TEXT NOT NULL
    );
    CREATE TABLE preferences (key INTEGER PRIMARY KEY CHECK(key = 1), data TEXT NOT NULL);
    CREATE TABLE local_worktrees (
      project_id TEXT PRIMARY KEY REFERENCES projects(id) ON DELETE CASCADE, data TEXT NOT NULL
    );
  `,
  "", // Version 3 migrates locally saved shortcut bindings.
  `
    CREATE TABLE workspace_layouts (
      project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
      worktree_path TEXT NOT NULL, data TEXT NOT NULL,
      PRIMARY KEY(project_id, worktree_path)
    );
    ALTER TABLE terminal_sessions ADD COLUMN resume_id TEXT;
  `,
  "", // Version 5 repairs stores that recorded v4 before resume metadata was added.
  `
    ALTER TABLE projects ADD COLUMN appearance TEXT;
    ALTER TABLE terminal_sessions ADD COLUMN title_mode TEXT NOT NULL DEFAULT 'manual';
  `,
  `
    ALTER TABLE terminal_snapshots ADD COLUMN cols INTEGER;
    ALTER TABLE terminal_snapshots ADD COLUMN rows INTEGER;
  `,
  "", // Version 8 upgrades the former stock terminal typography.
  "", // Version 9 adds the Command+, settings shortcut binding to saved preferences.
  `
    CREATE TABLE IF NOT EXISTS task_counters (
      key TEXT PRIMARY KEY,
      next_value INTEGER NOT NULL
    );
    INSERT OR IGNORE INTO task_counters (key, next_value) VALUES ('ORB', 1);

    CREATE TABLE IF NOT EXISTS task_workflow_states (
      id TEXT PRIMARY KEY,
      name TEXT NOT NULL UNIQUE,
      color TEXT NOT NULL,
      symbol TEXT NOT NULL,
      position REAL NOT NULL,
      is_default INTEGER NOT NULL DEFAULT 0,
      is_closed INTEGER NOT NULL DEFAULT 0,
      created_at TEXT NOT NULL
    );

    CREATE TABLE IF NOT EXISTS tasks (
      id TEXT PRIMARY KEY,
      project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
      title TEXT NOT NULL,
      description TEXT NOT NULL DEFAULT '',
      status TEXT NOT NULL,
      priority TEXT NOT NULL DEFAULT 'Medium',
      assignee TEXT NOT NULL DEFAULT 'Unassigned',
      label TEXT NOT NULL DEFAULT '',
      due_date TEXT NOT NULL DEFAULT '',
      blocked INTEGER NOT NULL DEFAULT 0,
      block_reason TEXT NOT NULL DEFAULT '',
      next_action TEXT NOT NULL DEFAULT '',
      position REAL NOT NULL DEFAULT 0,
      created_at TEXT NOT NULL,
      updated_at TEXT NOT NULL
    );
    CREATE INDEX IF NOT EXISTS idx_tasks_project_status ON tasks(project_id, status);

    CREATE TABLE IF NOT EXISTS task_checklist_items (
      id TEXT PRIMARY KEY,
      task_id TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
      text TEXT NOT NULL,
      done INTEGER NOT NULL DEFAULT 0,
      position REAL NOT NULL DEFAULT 0
    );

    CREATE TABLE IF NOT EXISTS task_notes (
      id TEXT PRIMARY KEY,
      task_id TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
      text TEXT NOT NULL,
      created_at TEXT NOT NULL
    );

    CREATE TABLE IF NOT EXISTS task_activity (
      id TEXT PRIMARY KEY,
      task_id TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
      kind TEXT NOT NULL,
      text TEXT NOT NULL,
      created_at TEXT NOT NULL
    );
  `,
];

type ProjectInput = Omit<LocalProject, "pinned" | "archived" | "position"> &
  Partial<Pick<LocalProject, "pinned" | "archived" | "position">>;
type SessionInput = TerminalSession & Partial<Omit<LocalSession, keyof TerminalSession>>;
export type Snapshot = {
  readonly sequence: number;
  readonly data: string;
  readonly truncated: boolean;
  readonly size?: { readonly cols: number; readonly rows: number };
};

function migrateWorkspaces(db: DatabaseSync) {
  const sessions = db.prepare(
    "SELECT id, worktree_path FROM terminal_sessions WHERE project_id = ?",
  );
  const save = db.prepare("INSERT INTO workspace_layouts VALUES (?, ?, ?)");
  for (const { project_id, data } of db
    .prepare("SELECT project_id, data FROM terminal_layouts")
    .all()) {
    if (typeof project_id !== "string" || typeof data !== "string") continue;
    const layout = JSON.parse(data) as Layout;
    const scopes = new Map(
      sessions.all(project_id).map((row) => [row.id, row.worktree_path ?? ""]),
    );
    const ids = terminalTabs(layout).flatMap((tab) =>
      panes(tab.root).map((pane) => pane.sessionId),
    );
    const paths = new Set(
      ids.flatMap((id) => {
        const path = scopes.get(id);
        return typeof path === "string" ? [path] : [];
      }),
    );
    for (const path of paths) {
      const outside = new Set(ids.filter((id) => scopes.get(id) !== path));
      save.run(project_id, path, JSON.stringify(removeTerminalSessions(layout, outside)));
    }
  }
  db.exec("DROP TABLE terminal_layouts");
}

export function openLocalStore(dbPath: string) {
  if (dbPath !== ":memory:") {
    mkdirSync(dirname(dbPath), { recursive: true, mode: 0o700 });
    const path = lstatSync(dbPath, { throwIfNoEntry: false });
    if (path && !path.isFile()) throw new Error("Orbit database must be a regular file");
  }
  const db = new DatabaseSync(dbPath);
  if (dbPath !== ":memory:" && process.platform !== "win32") chmodSync(dbPath, 0o600);
  const transaction = <A>(body: () => A) => {
    db.exec("BEGIN IMMEDIATE");
    try {
      const value = body();
      db.exec("COMMIT");
      return value;
    } catch (error) {
      db.exec("ROLLBACK");
      throw error;
    }
  };
  try {
    db.exec(`PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON; PRAGMA busy_timeout = 3000;
      CREATE TABLE IF NOT EXISTS schema_migrations (version INTEGER PRIMARY KEY, applied_at TEXT NOT NULL);`);
    transaction(() => {
      const applied = new Set(
        db
          .prepare("SELECT version FROM schema_migrations")
          .all()
          .map((row) => row.version),
      );
      if (
        [...applied].some((version) => typeof version !== "number" || version > migrations.length)
      ) {
        throw new Error("This database was opened by a newer Orbit version");
      }
      for (const [index, migration] of migrations.entries()) {
        if (applied.has(index + 1)) continue;
        if (migration) db.exec(migration);
        if (index === 2 || index === 3 || index === 5 || index === 8) {
          const data = db.prepare("SELECT data FROM preferences WHERE key = 1").get()?.data;
          if (typeof data === "string") {
            const previous = JSON.parse(data) as Preferences;
            db.prepare("UPDATE preferences SET data = ? WHERE key = 1").run(
              JSON.stringify({
                ...previous,
                presets: { ...defaultPreferences.presets, ...previous.presets },
                shortcuts: migrateShortcuts(previous.shortcuts),
              }),
            );
          }
        }
        if (index === 3) migrateWorkspaces(db);
        if (
          index === 4 &&
          !db
            .prepare("PRAGMA table_info(terminal_sessions)")
            .all()
            .some((column) => column.name === "resume_id")
        ) {
          db.exec("ALTER TABLE terminal_sessions ADD COLUMN resume_id TEXT");
        }
        if (index === 5) {
          const markDefault = db.prepare(
            "UPDATE terminal_sessions SET title_mode = 'default' WHERE preset = ? AND (title = ? OR title = ?)",
          );
          for (const [preset, label] of Object.entries(presetLabels))
            markDefault.run(preset, label, preset);
        }
        if (index === 7) {
          db.prepare(`UPDATE preferences SET data = json_set(data, '$.fontSize', ?, '$.lineHeight', ?)
            WHERE key = 1 AND json_extract(data, '$.fontFamily') = ?
              AND json_extract(data, '$.fontSize') = 14 AND json_extract(data, '$.lineHeight') = 1.55`).run(
            defaultPreferences.fontSize,
            defaultPreferences.lineHeight,
            defaultPreferences.fontFamily,
          );
        }
        if (index === 9) {
          const columns = new Set(
            db
              .prepare("PRAGMA table_info(terminal_sessions)")
              .all()
              .map((column) => String(column.name)),
          );
          if (!columns.has("is_agent_session")) {
            db.exec(
              "ALTER TABLE terminal_sessions ADD COLUMN is_agent_session INTEGER NOT NULL DEFAULT 0",
            );
          }
          if (!columns.has("archived")) {
            db.exec("ALTER TABLE terminal_sessions ADD COLUMN archived INTEGER NOT NULL DEFAULT 0");
          }
          if (!columns.has("last_used_at")) {
            db.exec("ALTER TABLE terminal_sessions ADD COLUMN last_used_at TEXT");
          }
          if (!columns.has("native_session_id")) {
            db.exec("ALTER TABLE terminal_sessions ADD COLUMN native_session_id TEXT");
          }
          if (!columns.has("native_session_source")) {
            db.exec("ALTER TABLE terminal_sessions ADD COLUMN native_session_source TEXT");
          }
          db.exec(`
            UPDATE terminal_sessions
              SET is_agent_session = 1
              WHERE is_agent_session = 0 AND preset IN ('claude', 'codex', 'antigravity', 'opencode');
            UPDATE terminal_sessions SET last_used_at = updated_at WHERE last_used_at IS NULL;
            UPDATE terminal_sessions
              SET native_session_id = resume_id, native_session_source = 'manual'
              WHERE resume_id IS NOT NULL AND resume_id != '' AND native_session_id IS NULL;
            CREATE INDEX IF NOT EXISTS idx_terminal_sessions_linked_task ON terminal_sessions(linked_task_id);
            CREATE INDEX IF NOT EXISTS idx_terminal_sessions_archived ON terminal_sessions(archived);
          `);
          const seedState = db.prepare(
            `INSERT OR IGNORE INTO task_workflow_states (id, name, color, symbol, position, is_default, is_closed, created_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)`,
          );
          const now = new Date().toISOString();
          for (const state of defaultWorkflowStates) {
            seedState.run(
              state.id,
              state.name,
              state.color,
              state.symbol,
              state.position,
              Number(state.isDefault),
              Number(state.isClosed),
              now,
            );
          }
        }
        db.prepare("INSERT INTO schema_migrations VALUES (?, ?)").run(
          index + 1,
          new Date().toISOString(),
        );
      }
    });
  } catch (error) {
    db.close();
    throw error;
  }

  const projectFields =
    "id, name, repo_path AS repoPath, created_at AS createdAt, pinned, archived, position, appearance";
  const sessionFields = `id, project_id AS projectId, title, preset, command, cwd, worktree_path AS worktreePath,
    branch, status, exit_code AS exitCode, linked_task_id AS linkedTaskId, created_at AS createdAt,
    updated_at AS updatedAt, pinned, position, notes, next_action AS nextAction, error, revision,
    resume_id AS resumeId, title_mode AS titleMode, is_agent_session AS isAgentSession,
    archived, last_used_at AS lastUsedAt, native_session_id AS nativeSessionId,
    native_session_source AS nativeSessionSource`;
  const project = (row: unknown) => {
    const { pinned, archived, appearance, ...value } = row as Omit<
      LocalProject,
      "pinned" | "archived" | "appearance"
    > & { pinned: number; archived: number; appearance: string | null };
    return {
      ...value,
      pinned: Boolean(pinned),
      archived: Boolean(archived),
      ...(appearance ? { appearance: JSON.parse(appearance) as ProjectAppearance } : {}),
    };
  };
  const session = (row: unknown): LocalSession => {
    const {
      pinned,
      resumeId,
      isAgentSession,
      archived,
      lastUsedAt,
      nativeSessionId,
      nativeSessionSource,
      ...value
    } = row as Omit<
      LocalSession,
      | "pinned"
      | "isAgentSession"
      | "archived"
      | "lastUsedAt"
      | "nativeSessionId"
      | "nativeSessionSource"
    > & {
      pinned: number;
      resumeId: string | null;
      isAgentSession: number;
      archived: number;
      lastUsedAt: string | null;
      nativeSessionId: string | null;
      nativeSessionSource: LocalSession["nativeSessionSource"] | null;
    };
    return {
      ...value,
      pinned: Boolean(pinned),
      isAgentSession: Boolean(isAgentSession),
      archived: Boolean(archived),
      lastUsedAt: lastUsedAt ?? value.updatedAt,
      nativeSessionId: nativeSessionId ?? null,
      nativeSessionSource: nativeSessionSource ?? null,
      ...(resumeId === null ? {} : { resume: { id: resumeId || null } }),
    };
  };
  const allProjects = db.prepare(
    `SELECT ${projectFields} FROM projects ORDER BY pinned DESC, position ASC, created_at DESC`,
  );
  const oneProject = db.prepare(`SELECT ${projectFields} FROM projects WHERE id = ?`);
  const allSessions = db.prepare(
    `SELECT ${sessionFields} FROM terminal_sessions ORDER BY pinned DESC, position ASC, created_at DESC`,
  );
  const projectSessions = db.prepare(
    `SELECT ${sessionFields} FROM terminal_sessions WHERE project_id = ? ORDER BY pinned DESC, position ASC, created_at DESC`,
  );
  const oneSession = db.prepare(`SELECT ${sessionFields} FROM terminal_sessions WHERE id = ?`);
  const writeProject =
    db.prepare(`INSERT INTO projects (id, name, repo_path, created_at, pinned, archived, position, appearance)
    VALUES (?, ?, ?, ?, ?, ?, ?, ?) ON CONFLICT(id) DO UPDATE SET name=excluded.name, repo_path=excluded.repo_path,
    pinned=excluded.pinned, archived=excluded.archived, position=excluded.position, appearance=excluded.appearance`);
  const writeSession = db.prepare(`INSERT INTO terminal_sessions (
      id, project_id, title, preset, command, cwd, worktree_path, branch, status, exit_code, linked_task_id,
      created_at, updated_at, pinned, position, notes, next_action, error, revision, resume_id, title_mode,
      is_agent_session, archived, last_used_at, native_session_id, native_session_source)
    VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
    ON CONFLICT(id) DO UPDATE SET title=excluded.title, cwd=excluded.cwd, branch=excluded.branch,
    status=excluded.status, exit_code=excluded.exit_code, linked_task_id=excluded.linked_task_id,
    updated_at=excluded.updated_at, pinned=excluded.pinned, position=excluded.position, notes=excluded.notes,
    next_action=excluded.next_action, error=excluded.error, revision=excluded.revision,
    resume_id=excluded.resume_id, title_mode=excluded.title_mode,
    is_agent_session=excluded.is_agent_session, archived=excluded.archived,
    last_used_at=excluded.last_used_at, native_session_id=excluded.native_session_id,
    native_session_source=excluded.native_session_source`);
  const readLayout = db.prepare(
    "SELECT data FROM workspace_layouts WHERE project_id = ? AND worktree_path = ?",
  );
  const writeLayout = db.prepare(
    "INSERT INTO workspace_layouts VALUES (?, ?, ?) ON CONFLICT(project_id, worktree_path) DO UPDATE SET data=excluded.data",
  );
  const readSnapshot = db.prepare(
    "SELECT sequence, data, truncated, cols, rows FROM terminal_snapshots WHERE session_id = ?",
  );
  const writeSnapshot = db.prepare(
    `INSERT INTO terminal_snapshots (session_id, sequence, data, truncated, cols, rows)
    VALUES (?, ?, ?, ?, ?, ?) ON CONFLICT(session_id) DO UPDATE SET sequence=excluded.sequence,
    data=excluded.data, truncated=excluded.truncated, cols=excluded.cols, rows=excluded.rows`,
  );

  const getSession = (id: string) => {
    const row = oneSession.get(id);
    return row ? session(row) : undefined;
  };
  const getLayout = (id: string, path?: string | null): Layout => {
    const row = readLayout.get(id, path ?? "");
    return typeof row?.data === "string"
      ? (JSON.parse(row.data) as Layout)
      : { root: null, focus: null };
  };
  const setLayout = (id: string, layout: Layout, path?: string | null) => {
    writeLayout.run(id, path ?? "", JSON.stringify(layout));
  };
  const detachSession = (current: LocalSession) => {
    const layout = getLayout(current.projectId, current.worktreePath);
    const next = removeTerminalSessions(layout, new Set([current.id]));
    if (next !== layout) setLayout(current.projectId, next, current.worktreePath);
  };
  const deleteSession = (id: string) =>
    transaction(() => {
      const current = getSession(id);
      if (!current) return;
      detachSession(current);
      db.prepare("DELETE FROM terminal_sessions WHERE id = ?").run(id);
    });

  return {
    dbPath,
    claimRuntime: (pid: number) => {
      transaction(() => {
        db.exec(`CREATE TABLE IF NOT EXISTS desktop_runtime_owner (
          singleton INTEGER PRIMARY KEY CHECK(singleton = 1), pid INTEGER NOT NULL
        )`);
        const owner = db.prepare("SELECT pid FROM desktop_runtime_owner WHERE singleton = 1").get();
        if (owner) {
          const existing = owner.pid;
          if (
            typeof existing !== "number" ||
            !Number.isSafeInteger(existing) ||
            existing <= 1 ||
            existing > 0x7fffffff
          )
            throw new Error("The Orbit runtime lease contains an invalid process ID");
          try {
            process.kill(existing, 0);
            throw new Error("Another Orbit runtime is using this workspace");
          } catch (error) {
            if ((error as NodeJS.ErrnoException).code !== "ESRCH") throw error;
          }
          db.exec("DELETE FROM desktop_runtime_owner WHERE singleton = 1");
        }
        db.prepare("INSERT INTO desktop_runtime_owner VALUES (1, ?)").run(pid);
      });
      return () => {
        db.prepare("DELETE FROM desktop_runtime_owner WHERE singleton = 1 AND pid = ?").run(pid);
      };
    },
    listProjects: () => allProjects.all().map(project),
    getProject: (id: string) => {
      const row = oneProject.get(id);
      return row ? project(row) : undefined;
    },
    upsertProject: (value: ProjectInput) => {
      writeProject.run(
        value.id,
        value.name,
        value.repoPath,
        value.createdAt,
        Number(value.pinned ?? false),
        Number(value.archived ?? false),
        value.position ?? 0,
        value.appearance ? JSON.stringify(value.appearance) : null,
      );
    },
    deleteProject: (id: string) => {
      db.prepare("DELETE FROM projects WHERE id = ?").run(id);
    },
    listSessions: (id?: string) => (id ? projectSessions.all(id) : allSessions.all()).map(session),
    getSession,
    upsertSession: (value: SessionInput) => {
      const inferredAgent =
        value.isAgentSession ??
        ["claude", "codex", "antigravity", "opencode"].includes(value.preset);
      writeSession.run(
        value.id,
        value.projectId,
        value.title,
        value.preset,
        value.command,
        value.cwd,
        value.worktreePath,
        value.branch,
        value.status,
        value.exitCode,
        value.linkedTaskId,
        value.createdAt,
        value.updatedAt,
        Number(value.pinned ?? false),
        value.position ?? 0,
        value.notes ?? "",
        value.nextAction ?? "",
        value.error ?? null,
        value.revision ?? 0,
        value.resume ? (value.resume.id ?? "") : null,
        value.titleMode ?? "manual",
        Number(inferredAgent),
        Number(value.archived ?? false),
        value.lastUsedAt ?? value.updatedAt,
        value.nativeSessionId ?? (value.resume?.id ? value.resume.id : null),
        value.nativeSessionSource ?? (value.resume?.id ? "manual" : null),
      );
    },
    deleteSession,
    detachSession,
    finishInterrupted: () => {
      db.prepare(`UPDATE terminal_sessions SET status='exited', error='Orbit runtime stopped', updated_at=?
        WHERE status IN ('running', 'idle')`).run(new Date().toISOString());
    },
    getLayout,
    setLayout,
    getSnapshot: (id: string): Snapshot | undefined => {
      const row = readSnapshot.get(id);
      if (!row) return;
      return {
        sequence: Number(row.sequence),
        data: String(row.data),
        truncated: Boolean(row.truncated),
        ...(typeof row.cols === "number" && typeof row.rows === "number"
          ? { size: { cols: row.cols, rows: row.rows } }
          : {}),
      };
    },
    setSnapshot: (id: string, value: Snapshot) => {
      writeSnapshot.run(
        id,
        value.sequence,
        value.data,
        Number(value.truncated),
        value.size?.cols ?? null,
        value.size?.rows ?? null,
      );
    },
    snapshotCount: () =>
      Number(db.prepare("SELECT count(*) AS count FROM terminal_snapshots").get()?.count),
    clearExitedSnapshots: () => {
      db.exec(
        "DELETE FROM terminal_snapshots WHERE session_id IN (SELECT id FROM terminal_sessions WHERE status IN ('exited', 'error'))",
      );
    },
    getPreferences: (): Preferences => {
      const data = db.prepare("SELECT data FROM preferences WHERE key = 1").get()?.data;
      return typeof data === "string" ? (JSON.parse(data) as Preferences) : defaultPreferences;
    },
    setPreferences: (value: Preferences) => {
      db.prepare(
        "INSERT INTO preferences VALUES (1, ?) ON CONFLICT(key) DO UPDATE SET data=excluded.data",
      ).run(JSON.stringify(value));
    },
    listCommands: () =>
      db
        .prepare(
          "SELECT id, project_id AS projectId, label, command FROM quick_commands ORDER BY label COLLATE NOCASE",
        )
        .all() as unknown as ReadonlyArray<QuickCommand>,
    setCommand: (value: QuickCommand) => {
      db.prepare(
        "INSERT INTO quick_commands VALUES (?, ?, ?, ?) ON CONFLICT(id) DO UPDATE SET project_id=excluded.project_id, label=excluded.label, command=excluded.command",
      ).run(value.id, value.projectId, value.label, value.command);
    },
    deleteCommand: (id: string) => {
      db.prepare("DELETE FROM quick_commands WHERE id = ?").run(id);
    },
    setWorktrees: (id: string, trees: ReadonlyArray<Worktree>) => {
      db.prepare(
        "INSERT INTO local_worktrees VALUES (?, ?) ON CONFLICT(project_id) DO UPDATE SET data=excluded.data",
      ).run(id, JSON.stringify(trees));
    },
    getWorktrees: (id: string): ReadonlyArray<Worktree> => {
      const data = db
        .prepare("SELECT data FROM local_worktrees WHERE project_id = ?")
        .get(id)?.data;
      return typeof data === "string" ? (JSON.parse(data) as ReadonlyArray<Worktree>) : [];
    },
    listWorkflowStates: (): ReadonlyArray<WorkflowState> =>
      db
        .prepare(
          `SELECT id, name, color, symbol, position, is_default AS isDefault, is_closed AS isClosed, created_at AS createdAt
           FROM task_workflow_states ORDER BY position ASC, created_at ASC`,
        )
        .all()
        .map((row) => {
          const item = row as Omit<WorkflowState, "isDefault" | "isClosed"> & {
            isDefault: number;
            isClosed: number;
          };
          return {
            ...item,
            isDefault: Boolean(item.isDefault),
            isClosed: Boolean(item.isClosed),
          };
        }),
    addWorkflowState: (state: WorkflowState) => {
      db.prepare(
        `INSERT INTO task_workflow_states (id, name, color, symbol, position, is_default, is_closed, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)`,
      ).run(
        state.id,
        state.name,
        state.color,
        state.symbol,
        state.position,
        Number(state.isDefault),
        Number(state.isClosed),
        state.createdAt,
      );
    },
    getWorkflowState: (id: string): WorkflowState | undefined => {
      const row = db
        .prepare(
          `SELECT id, name, color, symbol, position, is_default AS isDefault, is_closed AS isClosed, created_at AS createdAt
           FROM task_workflow_states WHERE id = ?`,
        )
        .get(id) as
        | (Omit<WorkflowState, "isDefault" | "isClosed"> & {
            isDefault: number;
            isClosed: number;
          })
        | undefined;
      if (!row) return undefined;
      return {
        ...row,
        isDefault: Boolean(row.isDefault),
        isClosed: Boolean(row.isClosed),
      };
    },
    updateWorkflowState: (
      id: string,
      oldName: string,
      next: Pick<WorkflowState, "name" | "color" | "symbol" | "isClosed">,
    ) =>
      transaction(() => {
        db.prepare(
          `UPDATE task_workflow_states SET name = ?, color = ?, symbol = ?, is_closed = ? WHERE id = ?`,
        ).run(next.name, next.color, next.symbol, Number(next.isClosed), id);
        if (next.name !== oldName) {
          db.prepare("UPDATE tasks SET status = ? WHERE status = ?").run(next.name, oldName);
        }
      }),
    reorderWorkflowStates: (ids: ReadonlyArray<string>) =>
      transaction(() => {
        const update = db.prepare("UPDATE task_workflow_states SET position = ? WHERE id = ?");
        ids.forEach((stateId, index) => {
          update.run(index, stateId);
        });
      }),
    deleteWorkflowState: (id: string, oldName: string, fallbackName: string): number =>
      transaction(() => {
        const result = db
          .prepare("UPDATE tasks SET status = ? WHERE status = ?")
          .run(fallbackName, oldName);
        db.prepare("DELETE FROM task_workflow_states WHERE id = ?").run(id);
        return Number(result.changes);
      }),
    nextTaskId: (prefix = "ORB"): string =>
      transaction(() => {
        const row = db
          .prepare("SELECT next_value AS nextValue FROM task_counters WHERE key = ?")
          .get(prefix);
        const existingMax = db
          .prepare("SELECT id FROM tasks WHERE id LIKE ?")
          .all(`${prefix}-%`)
          .reduce((max, item) => {
            const raw = String(item.id ?? "").slice(prefix.length + 1);
            const value = Number.parseInt(raw, 10);
            return Number.isFinite(value) && value > max ? value : max;
          }, 0);
        const current = typeof row?.nextValue === "number" ? row.nextValue : 1;
        const next = Math.max(current, existingMax + 1);
        db.prepare(
          "INSERT INTO task_counters (key, next_value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET next_value=excluded.next_value",
        ).run(prefix, next + 1);
        return `${prefix}-${next}`;
      }),
    listTasks: (projectId?: string): ReadonlyArray<LocalTask> => {
      const taskRows = (projectId
        ? db
            .prepare(
              `SELECT id, project_id AS projectId, title, description, status, priority, assignee, label,
                 due_date AS dueDate, blocked, block_reason AS blockReason, next_action AS nextAction,
                 position, created_at AS createdAt, updated_at AS updatedAt
                 FROM tasks WHERE project_id = ? ORDER BY position ASC, created_at ASC`,
            )
            .all(projectId)
        : db
            .prepare(
              `SELECT id, project_id AS projectId, title, description, status, priority, assignee, label,
                 due_date AS dueDate, blocked, block_reason AS blockReason, next_action AS nextAction,
                 position, created_at AS createdAt, updated_at AS updatedAt
                 FROM tasks ORDER BY position ASC, created_at ASC`,
            )
            .all()) as unknown as Array<
        Omit<LocalTask, "blocked" | "checks" | "notes" | "activity" | "priority"> & {
          blocked: number;
          priority: TaskPriority;
        }
      >;
      if (!taskRows.length) return [];
      const checksByTask = new Map<string, TaskChecklistItem[]>();
      for (const item of db
        .prepare(
          "SELECT id, task_id AS taskId, text, done, position FROM task_checklist_items ORDER BY position ASC, rowid ASC",
        )
        .all() as unknown as Array<Omit<TaskChecklistItem, "done"> & { done: number }>) {
        const group = checksByTask.get(item.taskId) ?? [];
        group.push({ ...item, done: Boolean(item.done) });
        checksByTask.set(item.taskId, group);
      }
      const notesByTask = new Map<string, TaskNote[]>();
      for (const item of db
        .prepare(
          "SELECT id, task_id AS taskId, text, created_at AS createdAt FROM task_notes ORDER BY created_at ASC, rowid ASC",
        )
        .all() as unknown as TaskNote[]) {
        const group = notesByTask.get(item.taskId) ?? [];
        group.push(item);
        notesByTask.set(item.taskId, group);
      }
      const activityByTask = new Map<string, TaskActivity[]>();
      for (const item of db
        .prepare(
          "SELECT id, task_id AS taskId, kind, text, created_at AS createdAt FROM task_activity ORDER BY created_at DESC, rowid DESC",
        )
        .all() as unknown as TaskActivity[]) {
        const group = activityByTask.get(item.taskId) ?? [];
        group.push(item);
        activityByTask.set(item.taskId, group);
      }
      return taskRows.map((row) => ({
        ...row,
        blocked: Boolean(row.blocked),
        checks: checksByTask.get(row.id) ?? [],
        notes: notesByTask.get(row.id) ?? [],
        activity: activityByTask.get(row.id) ?? [],
      }));
    },
    getTask: (id: string): LocalTask | undefined => {
      const row = db
        .prepare(
          `SELECT id, project_id AS projectId, title, description, status, priority, assignee, label,
           due_date AS dueDate, blocked, block_reason AS blockReason, next_action AS nextAction,
           position, created_at AS createdAt, updated_at AS updatedAt
           FROM tasks WHERE id = ?`,
        )
        .get(id) as
        | (Omit<LocalTask, "blocked" | "checks" | "notes" | "activity" | "priority"> & {
            blocked: number;
            priority: TaskPriority;
          })
        | undefined;
      if (!row) return undefined;
      const checks = (
        db
          .prepare(
            "SELECT id, task_id AS taskId, text, done, position FROM task_checklist_items WHERE task_id = ? ORDER BY position ASC, rowid ASC",
          )
          .all(id) as unknown as Array<Omit<TaskChecklistItem, "done"> & { done: number }>
      ).map((item) => ({ ...item, done: Boolean(item.done) }));
      const notes = db
        .prepare(
          "SELECT id, task_id AS taskId, text, created_at AS createdAt FROM task_notes WHERE task_id = ? ORDER BY created_at ASC, rowid ASC",
        )
        .all(id) as unknown as TaskNote[];
      const activity = db
        .prepare(
          "SELECT id, task_id AS taskId, kind, text, created_at AS createdAt FROM task_activity WHERE task_id = ? ORDER BY created_at DESC, rowid DESC",
        )
        .all(id) as unknown as TaskActivity[];
      return { ...row, blocked: Boolean(row.blocked), checks, notes, activity };
    },
    upsertTask: (task: Omit<LocalTask, "checks" | "notes" | "activity">) => {
      db.prepare(
        `INSERT INTO tasks (
          id, project_id, title, description, status, priority, assignee, label, due_date,
          blocked, block_reason, next_action, position, created_at, updated_at
        ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        ON CONFLICT(id) DO UPDATE SET
          project_id=excluded.project_id, title=excluded.title, description=excluded.description,
          status=excluded.status, priority=excluded.priority, assignee=excluded.assignee,
          label=excluded.label, due_date=excluded.due_date, blocked=excluded.blocked,
          block_reason=excluded.block_reason, next_action=excluded.next_action,
          position=excluded.position, updated_at=excluded.updated_at`,
      ).run(
        task.id,
        task.projectId,
        task.title,
        task.description,
        task.status,
        task.priority,
        task.assignee,
        task.label,
        task.dueDate,
        Number(task.blocked),
        task.blockReason,
        task.nextAction,
        task.position,
        task.createdAt,
        task.updatedAt,
      );
    },
    deleteTask: (id: string) =>
      transaction(() => {
        // Never delete Agent Sessions when a task is deleted; unlink them cleanly.
        db.prepare(
          "UPDATE terminal_sessions SET linked_task_id = NULL WHERE linked_task_id = ?",
        ).run(id);
        db.prepare("DELETE FROM tasks WHERE id = ?").run(id);
      }),
    upsertChecklistItem: (item: TaskChecklistItem) => {
      db.prepare(
        `INSERT INTO task_checklist_items (id, task_id, text, done, position)
         VALUES (?, ?, ?, ?, ?)
         ON CONFLICT(id) DO UPDATE SET text=excluded.text, done=excluded.done, position=excluded.position`,
      ).run(item.id, item.taskId, item.text, Number(item.done), item.position);
    },
    deleteChecklistItem: (taskId: string, checkId: string) => {
      db.prepare("DELETE FROM task_checklist_items WHERE id = ? AND task_id = ?").run(
        checkId,
        taskId,
      );
    },
    addTaskNote: (note: TaskNote) => {
      db.prepare("INSERT INTO task_notes (id, task_id, text, created_at) VALUES (?, ?, ?, ?)").run(
        note.id,
        note.taskId,
        note.text,
        note.createdAt,
      );
    },
    addTaskActivity: (item: TaskActivity) => {
      db.prepare(
        "INSERT INTO task_activity (id, task_id, kind, text, created_at) VALUES (?, ?, ?, ?, ?)",
      ).run(item.id, item.taskId, item.kind, item.text, item.createdAt);
    },
    close: () => {
      db.close();
    },
  };
}
export type LocalStore = ReturnType<typeof openLocalStore>;
