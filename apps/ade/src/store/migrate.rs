use std::collections::{HashMap, HashSet};

use super::*;

const VERSIONS: [Option<&str>; 14] = [
    Some(include_str!("../../migrations/01.sql")),
    Some(include_str!("../../migrations/02.sql")),
    None,
    Some(include_str!("../../migrations/04.sql")),
    None,
    Some(include_str!("../../migrations/06.sql")),
    Some(include_str!("../../migrations/07.sql")),
    None,
    None,
    Some(include_str!("../../migrations/10.sql")),
    None,
    Some(include_str!("../../migrations/12.sql")),
    None,
    Some(include_str!("../../migrations/14.sql")),
];

pub(super) fn run(db: &mut Connection) -> Result<()> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations
        (version INTEGER PRIMARY KEY, applied_at TEXT NOT NULL);",
    )?;
    let mut query = tx.prepare("SELECT version FROM schema_migrations ORDER BY version")?;
    let applied = query
        .query_map([], |row| row.get::<_, i64>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    drop(query);
    ensure!(
        applied.len() <= VERSIONS.len(),
        "This database was opened by a newer Orbit version"
    );
    ensure!(
        applied.iter().copied().eq(1..=applied.len() as i64),
        "Orbit database migration history is inconsistent"
    );
    for (index, sql) in VERSIONS.iter().enumerate().skip(applied.len()) {
        let version = index + 1;
        if let Some(sql) = sql {
            tx.execute_batch(sql)
                .with_context(|| format!("Apply Orbit schema version {version}"))?;
        }
        match version {
            3 | 9 | 11 | 13 => upgrade_shortcuts(&tx)?,
            4 => {
                move_workspace_layouts(&tx)?;
                upgrade_shortcuts(&tx)?;
            }
            5 => add_column(&tx, "resume_id", "TEXT")?,
            6 => {
                for (preset, label) in PRESETS {
                    tx.execute(
                        "UPDATE terminal_sessions SET title_mode='default' WHERE preset=?1
                        AND title IN (?1,?2)",
                        params![preset, label],
                    )?;
                }
                upgrade_shortcuts(&tx)?;
            }
            8 => {
                tx.execute("UPDATE preferences SET data=json_set(data,'$.fontSize',15,'$.lineHeight',1)
                    WHERE key=1 AND json_extract(data,'$.fontFamily')='JetBrains Mono, Menlo, monospace'
                    AND json_extract(data,'$.fontSize')=14 AND json_extract(data,'$.lineHeight')=1.55", [])?;
            }
            10 => agent_fields(&tx)?,
            _ => {}
        }
        tx.execute(
            "INSERT INTO schema_migrations VALUES (?1,?2)",
            params![version as i64, now()],
        )?;
    }
    tx.commit()?;
    Ok(())
}

fn add_column(tx: &Transaction<'_>, column: &str, declaration: &str) -> Result<()> {
    let exists = tx.query_row(
        "SELECT count(*) FROM pragma_table_info('terminal_sessions') WHERE name=?1",
        [column],
        |row| row.get::<_, i64>(0),
    )? != 0;
    if !exists {
        tx.execute_batch(&format!(
            "ALTER TABLE terminal_sessions ADD COLUMN {column} {declaration}"
        ))?;
    }
    Ok(())
}

fn upgrade_shortcuts(tx: &Transaction<'_>) -> Result<()> {
    if !tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM preferences WHERE key=1)",
        [],
        |row| row.get::<_, bool>(0),
    )? {
        return Ok(());
    }
    let mut settings = read_preferences(tx)?;
    let saved = std::mem::take(&mut settings.shortcuts);
    let former = HashMap::from([
        ("newSession", "Mod+Shift+Enter"),
        ("splitRight", "Mod+Alt+ArrowRight"),
        ("splitDown", "Mod+Alt+ArrowDown"),
        ("maximize", "Mod+Shift+M"),
        ("closePane", "Mod+Shift+Backspace"),
        ("nextTab", "Ctrl+PageDown"),
        ("previousTab", "Ctrl+PageUp"),
        ("git", "Mod+Shift+G"),
    ]);
    let custom: HashMap<_, _> = SHORTCUTS
        .into_iter()
        .filter_map(|(action, default)| {
            saved
                .get(action)
                .map(String::as_str)
                .filter(|binding| *binding != default && Some(binding) != former.get(action))
                .map(|binding| (action, binding))
        })
        .collect();
    let mut used: HashSet<_> = custom.values().copied().collect();
    for (action, default) in SHORTCUTS {
        let binding = if let Some(value) = custom.get(action) {
            *value
        } else if used.insert(default) {
            default
        } else {
            former
                .get(action)
                .copied()
                .filter(|value| used.insert(value))
                .unwrap_or("")
        };
        settings.shortcuts.insert(action.into(), binding.into());
    }
    write_preferences(tx, &settings)
}

fn move_workspace_layouts(tx: &Transaction<'_>) -> Result<()> {
    let mut query = tx.prepare("SELECT project_id,data FROM terminal_layouts")?;
    let mut sessions = tx.prepare(
        "SELECT id,coalesce(worktree_path,'') FROM terminal_sessions WHERE project_id=?1",
    )?;
    for entry in query.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            decode::<Layout>(1, &row.get::<_, String>(1)?)?,
        ))
    })? {
        let (project, layout) = entry?;
        let scopes = sessions
            .query_map([&project], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })?
            .collect::<rusqlite::Result<HashMap<_, _>>>()?;
        let used: HashSet<_> = layout
            .all_tabs()
            .iter()
            .flat_map(|tab| tab.root.ids())
            .filter_map(|id| scopes.get(id))
            .collect();
        for scope in used {
            let mut scoped = layout.clone();
            scoped.retain(|id| scopes.get(id) == Some(scope));
            write_layout(tx, &project, scope, &scoped)?;
        }
    }
    tx.execute("DROP TABLE terminal_layouts", [])?;
    Ok(())
}

fn agent_fields(tx: &Transaction<'_>) -> Result<()> {
    add_column(tx, "is_agent_session", "INTEGER NOT NULL DEFAULT 0")?;
    add_column(tx, "archived", "INTEGER NOT NULL DEFAULT 0")?;
    add_column(tx, "last_used_at", "TEXT")?;
    add_column(tx, "native_session_id", "TEXT")?;
    add_column(tx, "native_session_source", "TEXT")?;
    tx.execute_batch("UPDATE terminal_sessions SET is_agent_session=1
      WHERE preset IN ('claude','codex','antigravity','opencode');
      UPDATE terminal_sessions SET last_used_at=updated_at WHERE last_used_at IS NULL;
      UPDATE terminal_sessions SET native_session_id=resume_id,native_session_source='manual'
      WHERE resume_id IS NOT NULL AND resume_id!='' AND native_session_id IS NULL;
      CREATE INDEX IF NOT EXISTS idx_terminal_sessions_linked_task ON terminal_sessions(linked_task_id);
      CREATE INDEX IF NOT EXISTS idx_terminal_sessions_archived ON terminal_sessions(archived);")?;
    for (index, (key, name, color, symbol)) in [
        ("backlog", "Backlog", "#858585", "◌"),
        ("todo", "Todo", "#b5b5b5", "○"),
        ("in-progress", "In progress", "#d7ba7d", "◐"),
        ("review", "Review", "#c586c0", "◉"),
        ("done", "Done", "#6a9955", "✓"),
    ]
    .into_iter()
    .enumerate()
    {
        tx.execute(
            "INSERT OR IGNORE INTO task_workflow_states VALUES (?1,?2,?3,?4,?5,1,?6,?7)",
            params![
                format!("state-{key}"),
                name,
                color,
                symbol,
                index as i64,
                key == "done",
                now()
            ],
        )?;
    }
    Ok(())
}
