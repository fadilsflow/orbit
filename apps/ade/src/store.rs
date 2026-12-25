//! SQLite is the durable boundary between Orbit releases.

use std::{
    fs::{self, DirBuilder, File, OpenOptions},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    time::Duration,
};

use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, OptionalExtension, Row, Transaction, TransactionBehavior, params};
use uuid::Uuid;

use crate::{domain::*, layout::Layout};

mod chat;
mod migrate;
mod tasks;

pub struct Store {
    pub db: Connection,
    pub root: PathBuf,
    lease: File,
    owner: Option<i64>,
}

#[derive(Clone, Debug)]
pub struct Snapshot {
    pub sequence: i64,
    pub data: String,
    pub truncated: bool,
    pub cols: Option<u16>,
    pub rows: Option<u16>,
}

pub fn orbit_home() -> Result<PathBuf> {
    if let Some(value) = std::env::var_os("ORBIT_HOME") {
        return Ok(std::path::absolute(value)?);
    }
    Ok(PathBuf::from(std::env::var_os("HOME").context("HOME is missing")?).join(".orbit"))
}

impl Store {
    fn connect(root: &Path) -> Result<Self> {
        DirBuilder::new().recursive(true).mode(0o700).create(root)?;
        let root = root.canonicalize()?;
        let path = root.join("local.sqlite");
        let lease = private_file(&root.join("native-runtime.lock"))?;
        // The kernel releases this lock after a crash, without unlinking the lock inode.
        lease
            .try_lock()
            .context("Another native Orbit window already owns this workspace")?;
        private_file(&path)?;
        let db = Connection::open(&path)?;
        db.busy_timeout(Duration::from_secs(3))?;
        db.execute_batch("PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON;")?;
        Ok(Self {
            db,
            root,
            lease,
            owner: None,
        })
    }

    #[cfg(test)]
    pub fn open(root: &Path) -> Result<Self> {
        let mut store = Self::connect(root)?;
        migrate::run(&mut store.db)?;
        store.native_session_tables()?;
        Ok(store)
    }

    pub fn open_for_runtime(root: &Path) -> Result<Self> {
        let mut store = Self::connect(root)?;
        store.claim_runtime()?;
        if let Err(error) = migrate::run(&mut store.db).and_then(|()| store.native_session_tables())
        {
            store.shutdown()?;
            return Err(error);
        }
        Ok(store)
    }

    fn native_session_tables(&self) -> Result<()> {
        self.db.execute_batch(
            "CREATE TABLE IF NOT EXISTS native_terminal_providers (
            session_id TEXT PRIMARY KEY REFERENCES terminal_sessions(id) ON DELETE CASCADE,
            provider TEXT NOT NULL CHECK(provider IN ('codex','claude','antigravity','opencode'))
        );
        CREATE TABLE IF NOT EXISTS native_unread_sessions (
            session_id TEXT PRIMARY KEY REFERENCES terminal_sessions(id) ON DELETE CASCADE
        );",
        )?;
        Ok(())
    }

    pub fn observe_provider(&self, id: &str, provider: &str) -> Result<bool> {
        ensure!(
            crate::agent::is_provider(provider),
            "Unknown agent provider"
        );
        let session = self.session(id)?;
        if crate::agent::is_provider(&session.preset)
            || session.native_provider.as_deref() == Some(provider)
            || (session.native_provider.is_some() && session.native_id.is_some())
        {
            return Ok(false);
        }
        let tx = self.db.unchecked_transaction()?;
        tx.execute(
            "INSERT INTO native_terminal_providers VALUES (?1,?2) ON CONFLICT(session_id)
            DO UPDATE SET provider=excluded.provider",
            params![id, provider],
        )?;
        if session.native_provider.is_some() {
            tx.execute("UPDATE terminal_sessions SET native_session_id=NULL,resume_id=NULL,native_session_source=NULL
                WHERE id=?1 AND native_session_source!='manual'",[id])?;
        }
        tx.execute(
            "UPDATE terminal_sessions SET is_agent_session=1,last_used_at=?2 WHERE id=?1",
            params![id, now()],
        )?;
        tx.commit()?;
        Ok(true)
    }

    pub fn claim_runtime(&mut self) -> Result<()> {
        let owner = i64::from(std::process::id());
        #[cfg(target_os = "macos")]
        {
            // Detect an older Electron release that opened the database before it implemented
            // the shared lease. Database clients with other executables can remain connected.
            let output = crate::process::bounded(
                std::process::Command::new("/usr/sbin/lsof")
                    .args(["-Fpc", path_text(&self.root.join("local.sqlite"))?]),
                Duration::from_secs(2),
                64 * 1024,
            )?;
            ensure!(
                matches!(output.status.code(), Some(0 | 1)),
                "Could not check for an existing Orbit runtime"
            );
            let legacy = String::from_utf8_lossy(&output.stdout)
                .lines()
                .any(|line| matches!(line, "cnode" | "cElectron"));
            ensure!(
                !legacy,
                "The legacy Orbit runtime is using this workspace. Close it before opening native Orbit."
            );
        }
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS desktop_runtime_owner (
            singleton INTEGER PRIMARY KEY CHECK(singleton=1), pid INTEGER NOT NULL
        );",
        )?;
        let prior = tx
            .query_row(
                "SELECT pid FROM desktop_runtime_owner WHERE singleton=1",
                [],
                |row| row.get::<_, i32>(0),
            )
            .optional()?;
        if let Some(pid) = prior {
            ensure!(
                pid > 1,
                "The Orbit runtime lease contains an invalid process ID"
            );
            // A signal number of zero only checks whether another runtime's PID exists.
            let status = unsafe { libc::kill(pid, 0) };
            ensure!(
                status != 0 && std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH),
                "Another Orbit runtime is using this workspace"
            );
            tx.execute("DELETE FROM desktop_runtime_owner WHERE singleton=1", [])?;
        }
        tx.execute("INSERT INTO desktop_runtime_owner VALUES (1,?1)", [owner])?;
        tx.commit()?;
        self.owner = Some(owner);
        Ok(())
    }

    pub fn shutdown(self) -> Result<()> {
        if let Some(owner) = self.owner {
            self.db.execute(
                "DELETE FROM desktop_runtime_owner WHERE singleton=1 AND pid=?1",
                [owner],
            )?;
        }
        self.db.close().map_err(|(_, error)| error)?;
        self.lease.unlock()?;
        Ok(())
    }

    pub fn projects(&self) -> Result<Vec<Project>> {
        let mut query = self.db.prepare(
            "SELECT id, name, repo_path, pinned, archived, appearance FROM projects
             ORDER BY pinned DESC, position ASC, created_at DESC",
        )?;
        Ok(query
            .query_map([], project_row)?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub fn project(&self, id: &str) -> Result<Project> {
        self.db.query_row(
            "SELECT id, name, repo_path, pinned, archived, appearance FROM projects WHERE id=?1",
            [id], project_row,
        ).optional()?.context("Project is unavailable")
    }

    pub fn add_project(&self, path: &Path) -> Result<String> {
        let path = crate::git::canonical_folder(path)?;
        let path = path.to_str().context("Project folder name is not UTF-8")?;
        if let Some(id) = self
            .db
            .query_row(
                "SELECT id FROM projects WHERE repo_path=?1 ORDER BY archived, created_at LIMIT 1",
                [path],
                |row| row.get::<_, String>(0),
            )
            .optional()?
        {
            self.db
                .execute("UPDATE projects SET archived=0 WHERE id=?1", [&id])?;
            return Ok(id);
        }
        let id = Uuid::new_v4().to_string();
        let name = Path::new(path)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(path);
        self.db.execute(
            "INSERT INTO projects (id,name,repo_path,created_at) VALUES (?1,?2,?3,?4)",
            params![id, name, path, now()],
        )?;
        Ok(id)
    }

    pub fn delete_project(&self, id: &str) -> Result<()> {
        changed(self.db.execute("DELETE FROM projects WHERE id=?1", [id])?)
    }

    pub fn reorder_project(&self, id: &str, offset: isize) -> Result<()> {
        let project = self.project(id)?;
        let mut rows: Vec<_> = self
            .projects()?
            .into_iter()
            .filter(|item| item.pinned == project.pinned && item.archived == project.archived)
            .collect();
        let from = rows
            .iter()
            .position(|item| item.id == id)
            .context("Project is unavailable")?;
        let to = from.saturating_add_signed(offset).min(rows.len() - 1);
        rows.swap(from, to);
        let tx = self.db.unchecked_transaction()?;
        for (position, project) in rows.iter().enumerate() {
            tx.execute(
                "UPDATE projects SET position=?2 WHERE id=?1",
                params![project.id, position as i64],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn close_exited_layouts(&self, project: &str) -> Result<()> {
        let tx = self.db.unchecked_transaction()?;
        for session in self.sessions()?.into_iter().filter(|session| {
            session.project_id == project
                && !session.resume_pending
                && matches!(session.status.as_str(), "exited" | "error")
        }) {
            detach(
                &tx,
                project,
                session
                    .worktree
                    .as_deref()
                    .map(path_text)
                    .transpose()?
                    .unwrap_or(""),
                &session.id,
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn rename_project(&self, id: &str, name: &str) -> Result<()> {
        ensure!(!name.trim().is_empty(), "Enter a project name");
        changed(self.db.execute(
            "UPDATE projects SET name=?2 WHERE id=?1",
            params![id, name.trim()],
        )?)
    }

    pub fn pin_project(&self, id: &str, pin: bool) -> Result<()> {
        changed(self.db.execute(
            "UPDATE projects SET pinned=?2 WHERE id=?1",
            params![id, pin],
        )?)
    }

    pub fn archive_project(&self, id: &str, archive: bool) -> Result<()> {
        changed(self.db.execute(
            "UPDATE projects SET archived=?2 WHERE id=?1",
            params![id, archive],
        )?)
    }

    pub fn set_appearance(&self, id: &str, kind: &str, value: &str) -> Result<()> {
        ensure!(
            matches!(kind, "icon" | "letters" | "emoji" | "github"),
            "Unknown project appearance"
        );
        let value = serde_json::json!({ "kind": kind, "value": value.trim() });
        changed(self.db.execute(
            "UPDATE projects SET appearance=?2 WHERE id=?1",
            params![id, value.to_string()],
        )?)
    }

    pub fn sessions(&self) -> Result<Vec<Session>> {
        let mut query = self.db.prepare(&format!(
            "{SESSION_QUERY} ORDER BY pinned DESC, position ASC, created_at DESC"
        ))?;
        Ok(query
            .query_map([], session_row)?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub fn session(&self, id: &str) -> Result<Session> {
        self.db
            .query_row(&format!("{SESSION_QUERY} WHERE id=?1"), [id], session_row)
            .optional()?
            .context("Session is unavailable")
    }

    pub fn insert_session(
        &self,
        session: &Session,
        branch: Option<&str>,
        native_source: Option<&str>,
    ) -> Result<()> {
        self.db.execute(
            "INSERT INTO terminal_sessions (id,project_id,title,preset,command,cwd,worktree_path,
             branch,status,linked_task_id,created_at,updated_at,last_used_at,native_session_id,
             native_session_source,resume_id,is_agent_session,title_mode,transport)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?11,?11,?12,?13,?12,?14,'default',?15)",
            params![
                session.id,
                session.project_id,
                session.title,
                session.preset,
                session.command,
                path_text(&session.cwd)?,
                session.worktree.as_deref().map(path_text).transpose()?,
                branch,
                session.status,
                session.task_id,
                now(),
                session.native_id,
                native_source,
                session.is_agent_session,
                session.transport
            ],
        )?;
        Ok(())
    }

    pub fn session_status(
        &self,
        id: &str,
        status: &str,
        exit: Option<i64>,
        error: Option<&str>,
    ) -> Result<()> {
        changed(self.db.execute(
            "UPDATE terminal_sessions SET status=?2,exit_code=?3,error=?4,updated_at=?5,
             resume_pending=0,last_used_at=CASE WHEN ?2='running' THEN ?5 ELSE last_used_at END
             WHERE id=?1",
            params![id, status, exit, error, now()],
        )?)
    }

    pub fn finish_interrupted(&self) -> Result<()> {
        self.db.execute(
            "UPDATE terminal_sessions SET status='exited',resume_pending=1,
             error=NULL,updated_at=?1 WHERE status IN ('idle','running')",
            [now()],
        )?;
        Ok(())
    }

    pub fn pending_sessions(&self) -> Result<Vec<Session>> {
        let mut query = self.db.prepare(&format!(
            "{SESSION_QUERY} WHERE resume_pending=1 AND archived=0
             ORDER BY pinned DESC, position ASC, created_at DESC"
        ))?;
        Ok(query
            .query_map([], session_row)?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub fn set_last_cwd(&self, id: &str, cwd: Option<&Path>) -> Result<()> {
        self.db.execute(
            "UPDATE terminal_sessions SET last_cwd=?2 WHERE id=?1",
            params![id, cwd.map(path_text).transpose()?],
        )?;
        Ok(())
    }

    pub fn suspend_session(
        &self,
        id: &str,
        snapshot: &Snapshot,
        last_cwd: Option<&Path>,
    ) -> Result<()> {
        let tx = self.db.unchecked_transaction()?;
        save_snapshot(&tx, id, snapshot)?;
        tx.execute(
            "UPDATE terminal_sessions SET status='exited',exit_code=NULL,error=NULL,
             resume_pending=1,last_cwd=COALESCE(?2,last_cwd),updated_at=?3 WHERE id=?1",
            params![id, last_cwd.map(path_text).transpose()?, now()],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn session_notes(
        &self,
        id: &str,
        title: &str,
        notes: &str,
        next: &str,
        native: &str,
    ) -> Result<()> {
        ensure!(!title.trim().is_empty(), "Enter a session name");
        let native = (!native.trim().is_empty()).then(|| native.trim());
        changed(self.db.execute(
            "UPDATE terminal_sessions SET title=?2,notes=?3,next_action=?4,
             title_mode=CASE WHEN title=?2 THEN title_mode ELSE 'manual' END,updated_at=?5,
             native_session_source=CASE WHEN native_session_id IS ?6 THEN native_session_source
               WHEN ?6 IS NULL THEN NULL ELSE 'manual' END,
             native_session_id=?6,resume_id=?6,revision=revision+1 WHERE id=?1",
            params![id, title.trim(), notes, next, now(), native],
        )?)
    }

    pub fn archive_session(&self, id: &str, archived: bool) -> Result<()> {
        let session = self.session(id)?;
        ensure!(
            !archived || session.status != "running",
            "Stop the session before archiving"
        );
        let tx = self.db.unchecked_transaction()?;
        tx.execute(
            "UPDATE terminal_sessions SET archived=?2,resume_pending=CASE WHEN ?2 THEN 0 ELSE resume_pending END WHERE id=?1",
            params![id, archived],
        )?;
        if archived {
            let scope = session
                .worktree
                .as_deref()
                .map(path_text)
                .transpose()?
                .unwrap_or("");
            detach(&tx, &session.project_id, scope, id)?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn pin_session(&self, id: &str, pinned: bool) -> Result<()> {
        changed(self.db.execute(
            "UPDATE terminal_sessions SET pinned=?2 WHERE id=?1",
            params![id, pinned],
        )?)
    }

    pub fn rename_session(&self, id: &str, title: &str) -> Result<()> {
        ensure!(!title.trim().is_empty(), "Enter a session name");
        changed(self.db.execute(
            "UPDATE terminal_sessions SET title=?2,title_mode='manual',updated_at=?3,
             revision=revision+1 WHERE id=?1",
            params![id, title.trim(), now()],
        )?)
    }

    pub fn mark_session_unread(&self, id: &str, unread: bool) -> Result<()> {
        if unread {
            self.db.execute(
                "INSERT INTO native_unread_sessions VALUES (?1)
                ON CONFLICT(session_id) DO NOTHING",
                [id],
            )?;
        } else {
            self.db.execute(
                "DELETE FROM native_unread_sessions WHERE session_id=?1",
                [id],
            )?;
        }
        Ok(())
    }

    pub fn delete_session(&self, id: &str) -> Result<()> {
        let session = self.session(id)?;
        ensure!(
            session.status != "running",
            "Stop the session before deleting it"
        );
        let scope = session
            .worktree
            .as_deref()
            .map(path_text)
            .transpose()?
            .unwrap_or("");
        let tx = self.db.unchecked_transaction()?;
        detach(&tx, &session.project_id, scope, id)?;
        changed(tx.execute("DELETE FROM terminal_sessions WHERE id=?1", [id])?)?;
        tx.commit()?;
        Ok(())
    }

    pub fn layout(&self, project: &str, scope: Option<&Path>) -> Result<Layout> {
        Ok(load_layout(
            &self.db,
            project,
            scope.map(path_text).transpose()?.unwrap_or(""),
        )?)
    }

    pub fn save_layout(&self, project: &str, scope: Option<&Path>, layout: &Layout) -> Result<()> {
        write_layout(
            &self.db,
            project,
            scope.map(path_text).transpose()?.unwrap_or(""),
            layout,
        )?;
        Ok(())
    }

    pub fn snapshot(&self, id: &str) -> Result<Option<Snapshot>> {
        Ok(self.db.query_row(
            "SELECT sequence,data,truncated,cols,rows FROM terminal_snapshots WHERE session_id=?1",
            [id], |row| Ok(Snapshot { sequence: row.get(0)?, data: row.get(1)?,
                truncated: row.get(2)?, cols: row.get(3)?, rows: row.get(4)? }),
        ).optional()?)
    }

    pub fn save_snapshot(&self, id: &str, value: &Snapshot) -> Result<()> {
        save_snapshot(&self.db, id, value)
    }

    pub fn clear_exited_snapshots(&self) -> Result<()> {
        self.db.execute(
            "DELETE FROM terminal_snapshots WHERE session_id IN
            (SELECT id FROM terminal_sessions WHERE status IN ('exited','error') AND resume_pending=0)",
            [],
        )?;
        Ok(())
    }

    pub fn preferences(&self) -> Result<Preferences> {
        read_preferences(&self.db)
    }

    pub fn save_preferences(&self, preferences: &Preferences) -> Result<()> {
        write_preferences(&self.db, preferences)
    }

    pub fn commands(&self) -> Result<Vec<QuickCommand>> {
        let mut query = self.db.prepare(
            "SELECT id,project_id,label,command FROM quick_commands ORDER BY label COLLATE NOCASE",
        )?;
        Ok(query
            .query_map([], |r| {
                Ok(QuickCommand {
                    id: r.get(0)?,
                    project_id: r.get(1)?,
                    label: r.get(2)?,
                    command: r.get(3)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub fn save_command(
        &self,
        id: &str,
        project: Option<&str>,
        label: &str,
        command: &str,
    ) -> Result<()> {
        ensure!(
            !label.trim().is_empty() && !command.trim().is_empty(),
            "Enter a name and command"
        );
        self.db.execute("INSERT INTO quick_commands VALUES (?1,?2,?3,?4) ON CONFLICT(id)
            DO UPDATE SET label=excluded.label,command=excluded.command,project_id=excluded.project_id",
            params![id,project,label.trim(),command])?;
        Ok(())
    }

    pub fn delete_command(&self, id: &str) -> Result<()> {
        changed(
            self.db
                .execute("DELETE FROM quick_commands WHERE id=?1", [id])?,
        )
    }
}

pub fn path_text(path: &Path) -> Result<&str> {
    path.to_str().context("Folder name is not UTF-8")
}

fn changed(count: usize) -> Result<()> {
    ensure!(count == 1, "The requested record is unavailable");
    Ok(())
}

fn private_file(path: &Path) -> Result<File> {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)?;
    let metadata = file.metadata()?;
    ensure!(metadata.is_file(), "Orbit data must be in a regular file");
    if metadata.permissions().mode() & 0o777 != 0o600 {
        file.set_permissions(fs::Permissions::from_mode(0o600))?;
    }
    Ok(file)
}

fn project_row(row: &Row<'_>) -> rusqlite::Result<Project> {
    let appearance = row
        .get::<_, Option<String>>(5)?
        .map(|value| decode(5, &value))
        .transpose()?;
    Ok(Project {
        id: row.get(0)?,
        name: row.get(1)?,
        path: PathBuf::from(row.get::<_, String>(2)?),
        pinned: row.get(3)?,
        archived: row.get(4)?,
        appearance,
    })
}

const SESSION_QUERY: &str = "SELECT id,project_id,title,preset,command,cwd,worktree_path,status,
    linked_task_id,native_session_id,archived,pinned,notes,next_action,error,coalesce(last_used_at,updated_at),
    (SELECT provider FROM native_terminal_providers WHERE session_id=terminal_sessions.id),
    exit_code, EXISTS(SELECT 1 FROM native_unread_sessions WHERE session_id=terminal_sessions.id),
    is_agent_session,last_cwd,resume_pending,transport
    FROM terminal_sessions";

fn session_row(row: &Row<'_>) -> rusqlite::Result<Session> {
    Ok(Session {
        id: row.get(0)?,
        project_id: row.get(1)?,
        title: row.get(2)?,
        preset: row.get(3)?,
        command: row.get(4)?,
        cwd: PathBuf::from(row.get::<_, String>(5)?),
        worktree: row.get::<_, Option<String>>(6)?.map(PathBuf::from),
        status: row.get(7)?,
        task_id: row.get(8)?,
        native_id: row.get(9)?,
        archived: row.get(10)?,
        pinned: row.get(11)?,
        notes: row.get(12)?,
        next_action: row.get(13)?,
        error: row.get(14)?,
        last_used: row.get(15)?,
        native_provider: row.get(16)?,
        exit_code: row.get(17)?,
        unread: row.get(18)?,
        is_agent_session: row.get(19)?,
        last_cwd: row.get::<_, Option<String>>(20)?.map(PathBuf::from),
        resume_pending: row.get(21)?,
        transport: row.get(22)?,
    })
}

fn decode<T: serde::de::DeserializeOwned>(column: usize, value: &str) -> rusqlite::Result<T> {
    serde_json::from_str(value).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(
            column,
            rusqlite::types::Type::Text,
            Box::new(error),
        )
    })
}

fn save_snapshot(db: &Connection, id: &str, value: &Snapshot) -> Result<()> {
    db.execute(
        "INSERT INTO terminal_snapshots VALUES (?1,?2,?3,?4,?5,?6)
        ON CONFLICT(session_id) DO UPDATE SET sequence=excluded.sequence,data=excluded.data,
        truncated=excluded.truncated,cols=excluded.cols,rows=excluded.rows
        WHERE terminal_snapshots.sequence <= excluded.sequence",
        params![
            id,
            value.sequence,
            value.data,
            value.truncated,
            value.cols,
            value.rows
        ],
    )?;
    Ok(())
}

fn load_layout(db: &Connection, project: &str, scope: &str) -> rusqlite::Result<Layout> {
    Ok(db
        .query_row(
            "SELECT data FROM workspace_layouts WHERE project_id=?1 AND worktree_path=?2",
            params![project, scope],
            |row| decode(0, &row.get::<_, String>(0)?),
        )
        .optional()?
        .unwrap_or_default())
}

fn write_layout(
    db: &Connection,
    project: &str,
    scope: &str,
    layout: &Layout,
) -> rusqlite::Result<()> {
    let data = serde_json::to_string(layout)
        .map_err(|error| rusqlite::Error::ToSqlConversionFailure(error.into()))?;
    db.execute(
        "INSERT INTO workspace_layouts VALUES (?1,?2,?3)
        ON CONFLICT(project_id,worktree_path) DO UPDATE SET data=excluded.data",
        params![project, scope, data],
    )?;
    Ok(())
}

pub fn detach(db: &Connection, project: &str, scope: &str, id: &str) -> rusqlite::Result<()> {
    let mut layout = load_layout(db, project, scope)?;
    if layout
        .all_tabs()
        .iter()
        .any(|tab| tab.root.ids().any(|session| session == id))
    {
        layout.retain(|session| session != id);
        write_layout(db, project, scope, &layout)?;
    }
    Ok(())
}

fn read_preferences(db: &Connection) -> Result<Preferences> {
    let mut settings: Preferences = db
        .query_row("SELECT data FROM preferences WHERE key=1", [], |row| {
            decode(0, &row.get::<_, String>(0)?)
        })
        .optional()?
        .unwrap_or_default();
    for (preset, _) in PRESETS {
        settings.presets.entry(preset.into()).or_default();
    }
    for (action, binding) in SHORTCUTS {
        settings
            .shortcuts
            .entry(action.into())
            .or_insert_with(|| binding.into());
    }
    Ok(settings)
}

fn write_preferences(db: &Connection, settings: &Preferences) -> Result<()> {
    db.execute(
        "INSERT INTO preferences VALUES (1,?1) ON CONFLICT(key) DO UPDATE SET data=excluded.data",
        [serde_json::to_string(settings)?],
    )?;
    Ok(())
}
