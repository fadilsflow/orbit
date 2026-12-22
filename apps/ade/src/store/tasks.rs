use super::*;

const TASK_QUERY: &str = "SELECT id,project_id,title,description,status,priority,assignee,label,
    due_date,blocked,block_reason,next_action FROM tasks";

impl Store {
    pub fn tasks(&self) -> Result<Vec<Task>> {
        let mut query = self
            .db
            .prepare(&format!("{TASK_QUERY} ORDER BY position, created_at DESC"))?;
        Ok(query
            .query_map([], task_row)?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub fn task(&self, id: &str) -> Result<Task> {
        self.db
            .query_row(&format!("{TASK_QUERY} WHERE id=?1"), [id], task_row)
            .optional()?
            .context("Task is unavailable")
    }

    pub fn workflows(&self) -> Result<Vec<Workflow>> {
        let mut query = self.db.prepare(
            "SELECT id,name,color,symbol,is_closed FROM task_workflow_states ORDER BY position,created_at",
        )?;
        Ok(query
            .query_map([], |row| {
                Ok(Workflow {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    color: row.get(2)?,
                    symbol: row.get(3)?,
                    closed: row.get(4)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub fn save_workflow(&self, state: &Workflow) -> Result<()> {
        let name = state.name.trim();
        ensure!(
            !name.is_empty()
                && name.len() <= 40
                && name
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b" _-".contains(&c)),
            "Use 1–40 letters, numbers, spaces, underscores, or hyphens"
        );
        ensure!(
            state.color.len() == 7
                && state.color.starts_with('#')
                && state.color[1..].bytes().all(|b| b.is_ascii_hexdigit()),
            "Enter a color such as #9d9d9d"
        );
        let tx = self.db.unchecked_transaction()?;
        let existing = tx
            .query_row(
                "SELECT name FROM task_workflow_states WHERE id=?1",
                [&state.id],
                |row| row.get::<_, String>(0),
            )
            .optional()?;
        let duplicate = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM task_workflow_states WHERE
            name=?1 COLLATE NOCASE AND id!=?2)",
            params![name, state.id],
            |row| row.get::<_, bool>(0),
        )?;
        ensure!(!duplicate, "That workflow state name already exists");
        tx.execute(
            "INSERT INTO task_workflow_states VALUES (?1,?2,?3,?4,
            (SELECT coalesce(max(position)+1,0) FROM task_workflow_states),0,?5,?6)
            ON CONFLICT(id) DO UPDATE SET name=excluded.name,color=excluded.color,
            symbol=excluded.symbol,is_closed=excluded.is_closed",
            params![
                state.id,
                name,
                state.color,
                state.symbol,
                state.closed,
                now()
            ],
        )?;
        if let Some(old) = existing.filter(|old| old != name) {
            tx.execute(
                "UPDATE tasks SET status=?2,updated_at=?3 WHERE status=?1",
                params![old, name, now()],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn move_workflow(&self, id: &str, offset: isize) -> Result<()> {
        let mut states = self.workflows()?;
        let index = states
            .iter()
            .position(|state| state.id == id)
            .context("Workflow state is unavailable")?;
        let next = index.saturating_add_signed(offset).min(states.len() - 1);
        states.swap(index, next);
        let tx = self.db.unchecked_transaction()?;
        for (position, state) in states.iter().enumerate() {
            tx.execute(
                "UPDATE task_workflow_states SET position=?2 WHERE id=?1",
                params![state.id, position as i64],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn delete_workflow(&self, id: &str) -> Result<()> {
        let states = self.workflows()?;
        let old = states
            .iter()
            .find(|state| state.id == id)
            .context("Workflow state is unavailable")?;
        let fallback = states
            .iter()
            .find(|state| state.id != id)
            .context("At least one workflow state is required")?;
        let tx = self.db.unchecked_transaction()?;
        tx.execute(
            "UPDATE tasks SET status=?2,updated_at=?3 WHERE status=?1",
            params![old.name, fallback.name, now()],
        )?;
        tx.execute("DELETE FROM task_workflow_states WHERE id=?1", [id])?;
        tx.commit()?;
        Ok(())
    }

    pub fn task_detail(&self, id: &str) -> Result<TaskDetail> {
        self.task(id)?;
        let mut query = self.db.prepare(
            "SELECT id,text,done FROM task_checklist_items
            WHERE task_id=?1 ORDER BY position,id",
        )?;
        let checks = query
            .query_map([id], |r| {
                Ok(ChecklistItem {
                    id: r.get(0)?,
                    text: r.get(1)?,
                    done: r.get(2)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        let entries = |sql| -> Result<_> {
            let mut query = self.db.prepare(sql)?;
            Ok(query
                .query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect::<rusqlite::Result<_>>()?)
        };
        Ok(TaskDetail {
            checks,
            notes: entries(
                "SELECT text,created_at FROM task_notes WHERE task_id=?1 ORDER BY created_at DESC",
            )?,
            activity: entries(
                "SELECT text,created_at FROM task_activity WHERE task_id=?1 ORDER BY created_at DESC",
            )?,
        })
    }

    pub fn save_task(&self, task: &Task) -> Result<String> {
        self.save_task_with_session(task, None)
    }

    pub fn save_task_with_session(&self, task: &Task, session: Option<&str>) -> Result<String> {
        let session = session.map(|id| self.session(id)).transpose()?;
        if let Some(session) = &session {
            ensure!(
                task.id.is_empty()
                    && session.project_id == task.project_id
                    && session.task_id.is_none(),
                "To create a task from this session, unlink it from its current task and use its own project"
            );
            ensure!(
                crate::agent::is_provider(&session.preset) || session.native_provider.is_some(),
                "Only agent sessions can be linked to tasks"
            );
        }
        let project = self.project(&task.project_id)?;
        ensure!(!project.archived, "Restore the archived project first");
        let title = validate(&task.title, "Title", 200, true)?;
        let description = validate(&task.description, "Description", 50000, false)?;
        let assignee = validate(&task.assignee, "Assignee", 80, false)?;
        let assignee = if assignee.is_empty() {
            "Unassigned"
        } else {
            assignee
        };
        let label = validate(&task.label, "Label", 60, false)?;
        let due = validate(&task.due_date, "Due date", 40, false)?;
        let blocker = validate(&task.block_reason, "Blocker", 2000, false)?;
        let next = validate(&task.next_action, "Next action", 1000, false)?;
        ensure!(
            matches!(task.priority.as_str(), "Urgent" | "High" | "Medium" | "Low"),
            "Select a priority"
        );
        ensure!(
            self.workflows()?
                .iter()
                .any(|state| state.name == task.status),
            "Select an existing workflow state"
        );
        let old = if task.id.is_empty() {
            None
        } else {
            Some(self.task(&task.id)?)
        };
        ensure!(
            old.as_ref()
                .is_none_or(|previous| previous.project_id == task.project_id),
            "Task belongs to another project"
        );
        let tx = self.db.unchecked_transaction()?;
        let id = if old.is_some() {
            task.id.clone()
        } else {
            let counter: i64 = tx.query_row(
                "UPDATE task_counters SET next_value=max(next_value,
                  (SELECT coalesce(max(CAST(substr(id,5) AS INTEGER)),0)+1 FROM tasks WHERE id LIKE 'ORB-%'))+1
                  WHERE key='ORB' RETURNING next_value-1", [], |r| r.get(0),
            )?;
            format!("ORB-{counter}")
        };
        tx.execute("INSERT INTO tasks VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,
            ?13,?14,?14) ON CONFLICT(id) DO UPDATE SET title=excluded.title,description=excluded.description,
            status=excluded.status,priority=excluded.priority,assignee=excluded.assignee,label=excluded.label,
            due_date=excluded.due_date,blocked=excluded.blocked,block_reason=excluded.block_reason,
            next_action=excluded.next_action,updated_at=excluded.updated_at",
            params![id,project.id,title,description,task.status,task.priority,assignee,label,due,task.blocked,
                blocker,next,chrono::Utc::now().timestamp_millis(),now()])?;
        if let Some(old) = old {
            if old.status != task.status {
                activity(
                    &tx,
                    &id,
                    "status",
                    &format!("Moved from {} to {}", old.status, task.status),
                )?;
            }
            if old.priority != task.priority {
                activity(
                    &tx,
                    &id,
                    "priority",
                    &format!("Priority changed to {}", task.priority),
                )?;
            }
            if old.assignee != assignee {
                activity(
                    &tx,
                    &id,
                    "assignee",
                    &format!("Assignee changed to {assignee}"),
                )?;
            }
            if old.blocked != task.blocked {
                activity(
                    &tx,
                    &id,
                    "blocked",
                    if task.blocked {
                        "Marked as blocked"
                    } else {
                        "Blocker cleared"
                    },
                )?;
            }
        } else {
            activity(
                &tx,
                &id,
                "created",
                &format!("Task created in {}", project.name),
            )?;
        }
        if let Some(session) = session {
            changed(tx.execute(
                "UPDATE terminal_sessions SET linked_task_id=?2,updated_at=?3
                WHERE id=?1 AND linked_task_id IS NULL",
                params![session.id, id, now()],
            )?)?;
            activity(
                &tx,
                &id,
                "session-linked",
                &format!("Linked session {}", session.title),
            )?;
        }
        tx.commit()?;
        Ok(id)
    }

    pub fn delete_task(&self, id: &str) -> Result<()> {
        let tx = self.db.unchecked_transaction()?;
        tx.execute(
            "UPDATE terminal_sessions SET linked_task_id=NULL WHERE linked_task_id=?1",
            [id],
        )?;
        changed(tx.execute("DELETE FROM tasks WHERE id=?1", [id])?)?;
        tx.commit()?;
        Ok(())
    }

    pub fn add_check(&self, id: &str, text: &str) -> Result<()> {
        let text = validate(text, "Checklist item", 400, true)?;
        self.db.execute(
            "INSERT INTO task_checklist_items VALUES (?1,?2,?3,0,
            (SELECT coalesce(max(position)+1,0) FROM task_checklist_items WHERE task_id=?2))",
            params![Uuid::new_v4().to_string(), id, text],
        )?;
        Ok(())
    }

    pub fn set_check(&self, task: &str, id: &str, done: Option<bool>) -> Result<()> {
        changed(if let Some(done) = done {
            self.db.execute(
                "UPDATE task_checklist_items SET done=?3 WHERE id=?1 AND task_id=?2",
                params![id, task, done],
            )?
        } else {
            self.db.execute(
                "DELETE FROM task_checklist_items WHERE id=?1 AND task_id=?2",
                params![id, task],
            )?
        })
    }

    pub fn add_note(&self, id: &str, text: &str) -> Result<()> {
        let text = validate(text, "Note", 10000, true)?;
        self.db.execute(
            "INSERT INTO task_notes VALUES (?1,?2,?3,?4)",
            params![Uuid::new_v4().to_string(), id, text, now()],
        )?;
        Ok(())
    }

    pub fn link_session(&self, id: &str, task: Option<&str>) -> Result<()> {
        let session = self.session(id)?;
        ensure!(
            crate::agent::is_provider(&session.preset) || session.native_provider.is_some(),
            "Only provider sessions can be linked to tasks"
        );
        let tx = self.db.unchecked_transaction()?;
        if let Some(task) = task {
            let project: String =
                tx.query_row("SELECT project_id FROM tasks WHERE id=?1", [task], |r| {
                    r.get(0)
                })?;
            ensure!(
                project == session.project_id,
                "Task and session must belong to the same project"
            );
            ensure!(
                session
                    .task_id
                    .as_deref()
                    .is_none_or(|current| current == task),
                "Unlink the session from its current task first"
            );
            if session.task_id.as_deref() != Some(task) {
                activity(
                    &tx,
                    task,
                    "session-linked",
                    &format!("Linked session {}", session.title),
                )?;
            }
        } else if let Some(previous) = &session.task_id {
            activity(
                &tx,
                previous,
                "session-unlinked",
                &format!("Unlinked session {}", session.title),
            )?;
        }
        tx.execute(
            "UPDATE terminal_sessions SET linked_task_id=?2,updated_at=?3 WHERE id=?1",
            params![id, task, now()],
        )?;
        tx.commit()?;
        Ok(())
    }
}

fn validate<'a>(value: &'a str, label: &str, max: usize, required: bool) -> Result<&'a str> {
    let value = value.trim();
    ensure!(
        (!required || !value.is_empty()) && value.chars().count() <= max,
        "{label} needs {}–{max} characters",
        u8::from(required)
    );
    Ok(value)
}

pub(super) fn activity(
    db: &Connection,
    id: &str,
    kind: &str,
    text: &str,
) -> rusqlite::Result<usize> {
    db.execute(
        "INSERT INTO task_activity VALUES (?1,?2,?3,?4,?5)",
        params![Uuid::new_v4().to_string(), id, kind, text, now()],
    )
}

fn task_row(r: &Row<'_>) -> rusqlite::Result<Task> {
    Ok(Task {
        id: r.get(0)?,
        project_id: r.get(1)?,
        title: r.get(2)?,
        description: r.get(3)?,
        status: r.get(4)?,
        priority: r.get(5)?,
        assignee: r.get(6)?,
        label: r.get(7)?,
        due_date: r.get(8)?,
        blocked: r.get(9)?,
        block_reason: r.get(10)?,
        next_action: r.get(11)?,
    })
}
