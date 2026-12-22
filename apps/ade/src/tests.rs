use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::{Duration, Instant},
};

use anyhow::{Context, Result};
use rusqlite::Connection;
use tempfile::tempdir;

use crate::{
    agent,
    domain::{Preferences, Task},
    git,
    layout::{Direction, Layout},
    store::Store,
    terminal::{Screen, Terminal, geometry},
    workspace::{Launch, Scope, Workspace},
};

fn root() -> Result<tempfile::TempDir> {
    Ok(tempfile::Builder::new().prefix("orbit-test-").tempdir()?)
}

fn git_cmd(dir: &Path, args: &[&str]) -> Result<()> {
    let output = Command::new("/usr/bin/git")
        .current_dir(dir)
        .args(args)
        .output()?;
    anyhow::ensure!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(())
}

#[test]
fn upgrades_legacy_layouts_without_losing_session_data() -> Result<()> {
    let root = root()?;
    let db = Connection::open(root.path().join("local.sqlite"))?;
    db.execute_batch(include_str!("../migrations/01.sql"))?;
    db.execute_batch(include_str!("../migrations/02.sql"))?;
    db.execute_batch("CREATE TABLE schema_migrations(version INTEGER PRIMARY KEY,applied_at TEXT NOT NULL);
        INSERT INTO schema_migrations VALUES (1,'test'),(2,'test');
        INSERT INTO projects (id,name,repo_path,created_at) VALUES ('p','Project','/repo','test');
        INSERT INTO terminal_sessions (id,project_id,title,preset,cwd,worktree_path,status,created_at,updated_at)
        VALUES ('a','p','Codex','codex','/repo',NULL,'exited','test','test'),
               ('b','p','Other','shell','/other','/other','exited','test','test');
        INSERT INTO quick_commands VALUES ('quick','p','Check','git status');
        INSERT INTO terminal_snapshots VALUES ('a',7,'Saved terminal output',0);")?;
    let layout = serde_json::json!({
        "root":{"type":"split","splitId":"split-1","direction":"horizontal","ratio":0.44,
            "first":{"type":"leaf","paneId":"old-pane-a","sessionId":"a"},
            "second":{"type":"leaf","paneId":"old-pane-b","sessionId":"b"}},
        "focus":"a"
    });
    db.execute(
        "INSERT INTO terminal_layouts VALUES ('p',?1)",
        [layout.to_string()],
    )?;
    db.execute(
        "INSERT INTO preferences VALUES (1,?1)",
        [serde_json::json!({
            "theme":"dark","shortcuts":{"newSession":"Mod+Y"},"futureSetting":true
        })
        .to_string()],
    )?;
    drop(db);
    let store = Store::open(root.path())?;
    assert_eq!(store.sessions()?.len(), 2);
    assert_eq!(store.preferences()?.theme, "dark");
    assert_eq!(store.preferences()?.shortcuts["newSession"], "Mod+Y");
    assert_eq!(store.preferences()?.extra["futureSetting"], true);
    assert_eq!(store.snapshot("a")?.unwrap().data, "Saved terminal output");
    assert_eq!(store.commands()?[0].command, "git status");
    for (id, scope, pane) in [
        ("a", None, "old-pane-a"),
        ("b", Some(Path::new("/other")), "old-pane-b"),
    ] {
        let layout = store.layout("p", scope)?;
        let node = serde_json::to_value(layout.root.context("layout root missing")?)?;
        assert_eq!(node["sessionId"], id);
        assert_eq!(node["paneId"], pane);
        assert_eq!(node["type"], "leaf");
        assert_eq!(layout.focus.as_deref(), Some(id));
    }
    assert_eq!(store.workflows()?.len(), 5);
    store.shutdown()?;
    let store = Store::open(root.path())?;
    assert_eq!(
        store
            .db
            .query_row("SELECT count(*) FROM schema_migrations", [], |r| r
                .get::<_, i64>(0))?,
        10
    );
    store.shutdown()
}

#[test]
fn store_rejects_future_schema_and_concurrent_owner() -> Result<()> {
    let root = root()?;
    let mut store = Store::open(root.path())?;
    store.claim_runtime()?;
    assert!(Store::open(root.path()).is_err());
    store
        .db
        .execute("INSERT INTO schema_migrations VALUES (11,'test')", [])?;
    store.shutdown()?;
    assert!(
        Store::open(root.path())
            .err()
            .unwrap()
            .to_string()
            .contains("newer Orbit")
    );
    Ok(())
}

#[test]
fn preserves_tasks_sessions_and_atomic_workflow_updates() -> Result<()> {
    let root = root()?;
    let repo = root.path().join("project");
    fs::create_dir(&repo)?;
    let store = Store::open(root.path())?;
    let project = store.add_project(&repo)?;
    let mut task = Task {
        id: String::new(),
        project_id: project.clone(),
        title: "A local task".into(),
        description: "Check **offline**".into(),
        status: "Todo".into(),
        priority: "High".into(),
        assignee: "Riley".into(),
        label: "release".into(),
        due_date: String::new(),
        blocked: false,
        block_reason: String::new(),
        next_action: "Run".into(),
    };
    task.id = store.save_task(&task)?;
    assert_eq!(task.id, "ORB-1");
    store.add_check(&task.id, "Check file preservation")?;
    store.add_note(&task.id, "A local note")?;
    let mut state = store
        .workflows()?
        .into_iter()
        .find(|entry| entry.name == "Todo")
        .unwrap();
    state.name = "Queued".into();
    store.save_workflow(&state)?;
    assert_eq!(store.task(&task.id)?.status, "Queued");
    let detail = store.task_detail(&task.id)?;
    assert_eq!(detail.checks[0].text, "Check file preservation");
    assert_eq!(detail.notes[0].0, "A local note");
    store.delete_workflow(&state.id)?;
    assert_ne!(store.task(&task.id)?.status, "Queued");
    store.shutdown()
}

#[test]
fn workspace_uses_real_pty_and_persists_scrollback() -> Result<()> {
    let root = root()?;
    let repo = root.path().join("project");
    fs::create_dir(&repo)?;
    let mut core = Workspace::open(root.path())?;
    let project = core.store.add_project(&repo)?;
    let scope = Scope {
        project,
        worktree: None,
    };
    let update=core.start(scope.clone(),Launch{preset:"custom".into(),
        custom:Some("printf 'Orbit_%s\\n' PTY; stty size; IFS= read -r line; printf 'received=%s\\n' \"$line\"".into()),
        ..Launch::default()})?;
    let id = update.focus.context("terminal was not focused")?;
    core.resize(&id, 27, 79)?;
    core.input(&id, b"hello\r".to_vec())?;
    let until = Instant::now() + Duration::from_secs(4);
    while core.terminals.live.contains_key(&id) && Instant::now() < until {
        core.tick()?;
        thread::sleep(Duration::from_millis(15));
    }
    assert!(
        !core.terminals.live.contains_key(&id),
        "PTY child did not exit"
    );
    assert_eq!(core.store.session(&id)?.status, "exited");
    assert!(core.store.layout(&scope.project, None)?.root.is_none());
    let snapshot = core
        .store
        .snapshot(&id)?
        .context("snapshot was not saved")?;
    assert_eq!((snapshot.rows, snapshot.cols), (Some(27), Some(79)));
    let scrollback = Screen::new(Some(snapshot), 500, geometry(27, 79)).contents();
    assert!(
        scrollback.contains("Orbit_PTY") && scrollback.contains("received=hello"),
        "{scrollback}"
    );
    core.shutdown()?;
    let mut core = Workspace::open(root.path())?;
    assert_eq!(core.show_session(&id)?.frames.len(), 1);
    core.shutdown()
}

#[test]
fn captures_alternate_screen_with_exact_geometry() -> Result<()> {
    let size = geometry(15, 55);
    let mut command = portable_pty::CommandBuilder::new("/bin/sh");
    command.args([
        "-c",
        "printf 'normal\\033[?1049h\\033[2J\\033[Halternate'; sleep 30",
    ]);
    let mut terminal = Terminal::spawn(command, None, 100, size)?;
    let until = Instant::now() + Duration::from_secs(3);
    while !terminal.screen.contents().contains("alternate") && Instant::now() < until {
        terminal.tick()?;
        thread::sleep(Duration::from_millis(10));
    }
    let snap = terminal.screen.snapshot();
    assert_eq!(snap.cols, Some(55));
    assert!(snap.data.contains("normal"), "{}", snap.data);
    let screen = Screen::new(Some(snap), 100, size);
    assert!(screen.contents().contains("alternate"));
    terminal.refresh_process(&agent::processes()?);
    terminal.stop()?;
    let until = Instant::now() + Duration::from_secs(3);
    while Instant::now() < until {
        if terminal.tick()?.is_some() {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(15));
    }
    anyhow::bail!("PTY child did not stop")
}

#[test]
fn git_checks_worktree_scope_and_operates_on_literal_names() -> Result<()> {
    let root = root()?;
    let repo = root.path().join("checkout");
    let outside = root.path().join("other");
    fs::create_dir(&repo)?;
    fs::create_dir(&outside)?;
    git_cmd(&repo, &["init", "-q"])?;
    git_cmd(
        &repo,
        &[
            "-c",
            "user.name=Orbit",
            "-c",
            "user.email=orbit@example.invalid",
            "commit",
            "--allow-empty",
            "-qm",
            "Initial",
        ],
    )?;
    git_cmd(&outside, &["init", "-q"])?;
    let store = Store::open(root.path())?;
    let project = store.project(&store.add_project(&repo)?)?;
    assert!(git::checkout(&project, Some(&outside)).is_err());
    let name = "[literal].txt";
    fs::write(repo.join(name), "changed\n")?;
    assert!(git::diff(&project, None, "../other", false).is_err());
    assert!(git::diff(&project, None, name, false)?.contains("+changed"));
    git::stage(&project, None, name, false)?;
    assert_eq!(git::status(&project, None)?.files[0].staged, 'A');
    git::stage(&project, None, name, true)?;
    assert_eq!(git::status(&project, None)?.files[0].staged, '?');
    let path = git::create_worktree(&project, &store.root, "test-tree", "HEAD")?;
    assert_eq!(git::checkout(&project, Some(&path))?, path);
    git::remove_worktree(&project, &path, false)?;
    assert!(!path.exists());
    store.shutdown()
}

#[test]
fn native_provider_flags_and_resume_validation() -> Result<()> {
    let mut settings = Preferences::default();
    let directory = PathBuf::from("/tmp");
    let id = "00000000-0000-4000-8000-000000000001";
    for (provider, args) in [
        ("codex", vec!["resume", id]),
        ("claude", vec!["--resume", id]),
        ("antigravity", vec!["--conversation", id]),
    ] {
        settings.presets.get_mut(provider).unwrap().executable = "/bin/sh".into();
        let command = agent::launch(
            &settings,
            provider,
            &directory,
            None,
            agent::Mode::Resume(id),
        )?;
        assert_eq!(command.get_argv()[1..], args);
        assert!(
            agent::launch(
                &settings,
                provider,
                &directory,
                None,
                agent::Mode::Resume("--last")
            )
            .is_err()
        );
    }
    let root = tempdir()?;
    let mut executable = tempfile::NamedTempFile::new_in(root.path())?;
    executable.write_all(b"#!/bin/sh\nprintf '[{\"id\":\"ses_existing\"}]'\n")?;
    use std::os::unix::fs::PermissionsExt;
    executable
        .as_file()
        .set_permissions(fs::Permissions::from_mode(0o700))?;
    let path = executable.into_temp_path();
    settings.presets.get_mut("opencode").unwrap().executable = path.display().to_string();
    let command = agent::launch(
        &settings,
        "opencode",
        root.path(),
        None,
        agent::Mode::Resume("ses_existing"),
    )?;
    assert_eq!(command.get_argv()[1..], ["--session", "ses_existing"]);
    assert!(
        agent::launch(
            &settings,
            "opencode",
            root.path(),
            None,
            agent::Mode::Resume("ses_missing")
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn layout_split_tab_switch_and_removal_keep_stable_panes() {
    let mut layout = Layout::default();
    layout.add("shell", None);
    layout.add("agent", Some(Direction::Horizontal));
    layout.add("history", None);
    let tabs = layout.all_tabs();
    assert_eq!(tabs.len(), 2);
    layout.activate(&tabs[0].id);
    assert_eq!(
        layout.root.as_ref().unwrap().ids().collect::<Vec<_>>(),
        ["shell", "agent"]
    );
    layout.retain(|id| id != "agent");
    assert_eq!(layout.focus.as_deref(), Some("shell"));
    assert_eq!(layout.all_tabs().len(), 2);
    layout.move_pane("shell", "history", Some((Direction::Vertical, true)));
    assert_eq!(layout.all_tabs().len(), 1);
    assert_eq!(
        layout.root.as_ref().unwrap().ids().collect::<Vec<_>>(),
        ["shell", "history"]
    );
}
