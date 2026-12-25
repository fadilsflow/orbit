use std::{
    fs,
    io::Write,
    os::unix::fs::PermissionsExt,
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
    chat::{ChatRole, ChatStatus, ChatThread},
    domain::{AgentState, LaunchConfig, Preferences, Task},
    git,
    layout::{Direction, Layout},
    store::Store,
    terminal::{Screen, Terminal, geometry},
    workspace::{Launch, RetireSession, Scope, Workspace},
};

fn root() -> Result<tempfile::TempDir> {
    Ok(tempfile::Builder::new().prefix("orbit-test-").tempdir()?)
}

#[test]
fn unified_sidebar_preferences_round_trip_without_migrating_sessions() -> Result<()> {
    let root = root()?;
    let store = Store::open(root.path())?;
    let mut preferences = store.preferences()?;
    assert!(!preferences.sidebar_group_by_project);
    assert!(!preferences.sidebar_active_only);
    assert!(!preferences.sidebar_sessions_collapsed);
    preferences.sidebar_group_by_project = true;
    preferences.sidebar_active_only = true;
    preferences.sidebar_sessions_collapsed = true;
    preferences.sidebar_project_filter = Some("project-stable-id".into());
    preferences
        .sidebar_expanded_projects
        .insert("project-stable-id".into(), false);
    store.save_preferences(&preferences)?;
    let restored = store.preferences()?;
    assert!(restored.sidebar_group_by_project);
    assert!(restored.sidebar_active_only);
    assert!(restored.sidebar_sessions_collapsed);
    assert_eq!(
        restored.sidebar_project_filter.as_deref(),
        Some("project-stable-id")
    );
    assert_eq!(
        restored.sidebar_expanded_projects.get("project-stable-id"),
        Some(&false)
    );
    assert!(store.sessions()?.is_empty());
    store.shutdown()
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
            "theme":"dark","shortcuts":{"newSession":"Mod+Y","git":"Mod+Shift+G"},"futureSetting":true
        })
        .to_string()],
    )?;
    drop(db);
    let store = Store::open(root.path())?;
    assert_eq!(store.sessions()?.len(), 2);
    assert_eq!(store.preferences()?.theme, "dark");
    assert_eq!(store.preferences()?.shortcuts["newSession"], "Mod+Y");
    assert_eq!(store.preferences()?.shortcuts["git"], "Mod+L");
    assert_eq!(store.preferences()?.shortcuts["fullscreen"], "Mod+Shift+F");
    assert_eq!(store.preferences()?.shortcuts["zoomIn"], "Mod+=");
    assert_eq!(store.preferences()?.shortcuts["zoomOut"], "Mod+-");
    assert_eq!(store.preferences()?.shortcuts["zoomReset"], "Mod+0");
    assert_eq!(store.preferences()?.shortcuts["selectTab1"], "Mod+1");
    assert_eq!(store.preferences()?.shortcuts["selectTab9"], "Mod+9");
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
        14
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
        .execute("INSERT INTO schema_migrations VALUES (15,'test')", [])?;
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
    let repo = root.path().canonicalize()?.join("project");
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
    let mut terminal = Terminal::spawn(command, None, 100, size, None)?;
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
fn shell_joins_agent_history_only_after_a_foreground_provider_runs() -> Result<()> {
    let root = root()?;
    let repo = root.path().join("project");
    fs::create_dir(&repo)?;
    let provider = root.path().join("opencode");
    fs::copy("/bin/cat", &provider)?;
    #[cfg(target_os = "macos")]
    {
        // A copy outside /bin cannot run with the original platform signature.
        let status = Command::new("/usr/bin/codesign")
            .args(["--force", "--sign", "-"])
            .arg(&provider)
            .output()?;
        anyhow::ensure!(
            status.status.success(),
            "Could not sign the PTY test fixture"
        );
    }
    let mut core = Workspace::open(root.path())?;
    let project = core.store.add_project(&repo)?;
    let scope = Scope {
        project,
        worktree: None,
    };
    let id = core
        .start(
            scope.clone(),
            Launch {
                preset: "custom".into(),
                custom: Some(format!(
                    "read -r line; '{}' ; read -r line",
                    provider.display()
                )),
                ..Launch::default()
            },
        )?
        .focus
        .context("Session did not open")?;
    assert_eq!(core.store.session(&id)?.agent_state(None), None);

    core.input(&id, b"launch\n".to_vec())?;
    let until = Instant::now() + Duration::from_secs(4);
    while core.store.session(&id)?.native_provider.is_none() && Instant::now() < until {
        core.tick()?;
        thread::sleep(Duration::from_millis(20));
    }
    let terminal = &core.terminals.live[&id];
    let processes = agent::processes()?;
    let owned = agent::descendants(&processes, terminal.pid);
    let observed: Vec<_> = processes
        .iter()
        .filter(|row| owned.contains(&row.pid))
        .map(|row| (&row.name, row.pid, row.group, row.foreground))
        .collect();
    assert_eq!(
        core.store.session(&id)?.native_provider.as_deref(),
        Some("opencode"),
        "{observed:?}"
    );
    assert_eq!(core.store.sessions()?.len(), 1);

    core.input(&id, vec![4])?;
    let until = Instant::now() + Duration::from_secs(4);
    while core.terminals.live[&id].process.is_some() && Instant::now() < until {
        core.tick()?;
        thread::sleep(Duration::from_millis(20));
    }
    let session = core.store.session(&id)?;
    assert_eq!(session.status, "running");
    assert!(core.terminals.live[&id].process.is_none());
    assert_eq!(session.agent_state(None), Some(AgentState::Stopped));
    core.shutdown()
}

#[test]
fn agent_activity_and_sidebar_actions_preserve_local_history() -> Result<()> {
    let root = root()?;
    let repo = root.path().join("project");
    fs::create_dir(&repo)?;
    let mut core = Workspace::open(root.path())?;
    let project = core.store.add_project(&repo)?;
    let scope = Scope {
        project,
        worktree: None,
    };
    let mut preferences = core.store.preferences()?;
    let codex = preferences.presets.get_mut("codex").unwrap();
    codex.executable = "/bin/sh".into();
    codex.args = vec![
        "-c".into(),
        "while read -r activity; do printf '\\033]7501;app=codex:state=%s\\007' \"$activity\"; done".into(),
    ];
    core.store.save_preferences(&preferences)?;
    let id = core
        .start(
            scope.clone(),
            Launch {
                preset: "codex".into(),
                ..Launch::default()
            },
        )?
        .focus
        .context("Agent did not open")?;
    assert_eq!(
        core.store.session(&id)?.agent_state(None),
        Some(AgentState::Ready)
    );
    for (input, expected) in [
        ("working\n", AgentState::Working),
        ("blocked\n", AgentState::Attention),
        ("done\n", AgentState::Done),
        ("error\n", AgentState::Failed),
    ] {
        core.input(&id, input.as_bytes().to_vec())?;
        let until = Instant::now() + Duration::from_secs(3);
        loop {
            core.tick()?;
            let term = &core.terminals.live[&id];
            let observed = ("codex".into(), term.activity.clone());
            if core.store.session(&id)?.agent_state(Some(&observed)) == Some(expected) {
                break;
            }
            anyhow::ensure!(
                Instant::now() < until,
                "Missing agent activity {expected:?}"
            );
            thread::sleep(Duration::from_millis(15));
        }
    }
    core.store.rename_session(&id, "  Review changes  ")?;
    core.store.pin_session(&id, true)?;
    core.store.mark_session_unread(&id, true)?;
    assert!(core.store.session(&id)?.unread);
    core.show_session(&id)?;
    assert!(!core.store.session(&id)?.unread);
    core.store.mark_session_unread(&id, true)?;

    core.retire_session(&id, RetireSession::Archive)?;
    let until = Instant::now() + Duration::from_secs(4);
    while core.terminals.live.contains_key(&id) && Instant::now() < until {
        core.tick()?;
        thread::sleep(Duration::from_millis(20));
    }
    let archived = core.store.session(&id)?;
    assert!(archived.archived);
    assert_eq!(archived.agent_state(None), Some(AgentState::Stopped));
    assert!(core.store.layout(&scope.project, None)?.root.is_none());
    assert!(core.store.snapshot(&id)?.is_some());
    core.shutdown()?;

    let mut core = Workspace::open(root.path())?;
    let archived = core.store.session(&id)?;
    assert_eq!(archived.title, "Review changes");
    assert!(archived.pinned && archived.unread);
    core.store.archive_session(&id, false)?;
    core.show_session(&id)?;
    core.retire_session(&id, RetireSession::Delete)?;
    assert!(core.store.session(&id).is_err());
    assert!(core.store.snapshot(&id)?.is_none());
    assert!(core.store.layout(&scope.project, None)?.root.is_none());
    core.shutdown()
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
    let initial_status = git::status(&project, None)?;
    assert!(initial_status.repository);
    assert_eq!(
        initial_status.branches,
        [initial_status.branch.clone().unwrap()]
    );
    assert!(git::checkout(&project, Some(&outside)).is_err());
    let name = "[literal].txt";
    fs::write(repo.join(name), "changed\n")?;
    assert!(git::diff(&project, None, "../other", false).is_err());
    assert!(git::diff(&project, None, name, false)?.contains("+changed"));
    git::stage(&project, None, name, false)?;
    assert_eq!(git::status(&project, None)?.files[0].staged, 'A');
    git::stage(&project, None, name, true)?;
    assert_eq!(git::status(&project, None)?.files[0].staged, '?');
    git::discard(&project, None, name)?;
    assert!(!repo.join(name).exists());
    fs::write(repo.join(name), "changed\n")?;
    git::stage_all(&project, None)?;
    assert_eq!(git::status(&project, None)?.files[0].staged, 'A');
    assert!(git::commit(&project, None, "  Add literal file  ").is_ok());
    assert!(git::status(&project, None)?.files.is_empty());
    fs::write(repo.join(name), "unstaged edit\n")?;
    git::discard(&project, None, name)?;
    assert_eq!(fs::read_to_string(repo.join(name))?, "changed\n");
    assert!(git::commit(&project, None, "").is_err());
    git_cmd(&repo, &["branch", "feature/sidebar"])?;
    git::switch_branch(&project, None, "feature/sidebar")?;
    assert_eq!(
        git::status(&project, None)?.branch.as_deref(),
        Some("feature/sidebar")
    );
    git::switch_branch(&project, None, initial_status.branch.as_deref().unwrap())?;
    let remote = root.path().join("remote.git");
    fs::create_dir(&remote)?;
    git_cmd(&remote, &["init", "--bare", "-q"])?;
    git_cmd(
        &repo,
        &[
            "remote",
            "add",
            "origin",
            remote.to_str().context("non-UTF8 path")?,
        ],
    )?;
    git::fetch(&project, None)?;
    let branch = git::status(&project, None)?
        .branch
        .context("test repository has no branch")?;
    git_cmd(&repo, &["push", "-u", "origin", &branch])?;
    let committed_name = "committed-only.txt";
    fs::write(repo.join(committed_name), "pushed through Source Control\n")?;
    git::stage(&project, None, committed_name, false)?;
    git::commit(&project, None, "Add committed-only file")?;
    let ahead_status = git::status(&project, None)?;
    assert_eq!(ahead_status.ahead, 1);
    let expected_upstream = format!("origin/{branch}");
    assert_eq!(
        ahead_status.upstream.as_deref(),
        Some(expected_upstream.as_str())
    );
    assert_eq!(ahead_status.committed_files.len(), 1);
    assert_eq!(ahead_status.committed_files[0].path, committed_name);
    assert!(ahead_status.committed_files[0].additions > 0);
    git::push(&project, None)?;
    let pushed_status = git::status(&project, None)?;
    assert_eq!(pushed_status.ahead, 0);
    assert!(pushed_status.committed_files.is_empty());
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

fn executable_script(path: &Path, body: &str) -> Result<()> {
    fs::write(path, body)?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
    Ok(())
}

fn wait_for_screen_count(core: &mut Workspace, id: &str, needle: &str, count: usize) -> Result<()> {
    let until = Instant::now() + Duration::from_secs(6);
    while Instant::now() < until {
        core.tick()?;
        if core
            .terminals
            .live
            .get(id)
            .is_some_and(|terminal| terminal.screen.contents().matches(needle).count() >= count)
        {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(20));
    }
    anyhow::bail!("Terminal {id} did not show {count} copies of {needle:?}")
}

fn wait_for_text(path: &Path, needle: &str) -> Result<String> {
    let until = Instant::now() + Duration::from_secs(4);
    while Instant::now() < until {
        if let Ok(text) = fs::read_to_string(path)
            && text.contains(needle)
        {
            return Ok(text);
        }
        thread::sleep(Duration::from_millis(20));
    }
    anyhow::bail!("{} did not contain {needle:?}", path.display())
}

#[test]
fn shell_continues_after_clean_shutdown_with_history_scrollback_and_cwd() -> Result<()> {
    let root = root()?;
    let repo = root.path().join("project");
    let nested = repo.join("nested");
    fs::create_dir_all(&nested)?;
    let home = root.path().join("home");
    fs::create_dir_all(&home)?;
    let history = home.join(".zsh_history");
    let wrapper = root.path().join("shell-wrapper");
    executable_script(
        &wrapper,
        &format!(
            "#!/bin/sh\nHOME='{}' HISTFILE='{}' HISTSIZE=100 SAVEHIST=100 exec /bin/zsh -i\n",
            home.display(),
            history.display()
        ),
    )?;
    let mut preferences = Preferences::default();
    preferences.presets.get_mut("shell").unwrap().executable = wrapper.display().to_string();
    let mut core = Workspace::open(root.path())?;
    let project = core.store.add_project(&repo)?;
    core.store.save_preferences(&preferences)?;
    let scope = Scope {
        project,
        worktree: None,
    };
    core.select(scope.clone())?;
    let id = core
        .start(
            scope.clone(),
            Launch {
                preset: "shell".into(),
                ..Launch::default()
            },
        )?
        .focus
        .context("Shell did not open")?;
    core.input(&id, b"cd nested && echo ORBIT_SHELL_READY\n".to_vec())?;
    wait_for_screen_count(&mut core, &id, "ORBIT_SHELL_READY", 2)?;
    core.shutdown()?;

    let canonical_nested = nested.canonicalize()?;
    let history_text = fs::read_to_string(&history).context("Shell history was not flushed")?;
    assert!(
        history_text.contains("cd nested && echo ORBIT_SHELL_READY"),
        "{history_text}"
    );
    let mut core = Workspace::open(root.path())?;
    let session = core.store.session(&id)?;
    assert_eq!(session.status, "exited");
    assert!(session.resume_pending);
    assert_eq!(
        session.last_cwd.as_deref(),
        Some(canonical_nested.as_path())
    );
    let snapshot = core
        .store
        .snapshot(&id)?
        .context("Shell snapshot missing")?;
    assert!(
        Screen::new(Some(snapshot), 500, geometry(32, 110))
            .contents()
            .contains("ORBIT_SHELL_READY")
    );

    let startup = core.startup()?;
    assert!(startup.frames.iter().any(|(frame_id, _)| frame_id == &id));
    let update = core.continue_pending(&scope)?;
    assert!(update.frames.iter().any(|(frame_id, _)| frame_id == &id));
    let session = core.store.session(&id)?;
    assert_eq!(session.status, "running");
    assert!(!session.resume_pending);
    assert!(core.terminals.live.contains_key(&id));
    core.input(&id, b"pwd; echo ORBIT_SHELL_CONTINUED\n".to_vec())?;
    wait_for_screen_count(&mut core, &id, "ORBIT_SHELL_CONTINUED", 2)?;
    let contents = core.terminals.live[&id].screen.contents();
    assert!(
        contents.contains(&canonical_nested.display().to_string()),
        "{contents}"
    );
    assert!(contents.contains("ORBIT_SHELL_READY"), "{contents}");
    core.shutdown()
}

#[test]
fn pending_agents_resume_exactly_without_changing_layout() -> Result<()> {
    let root = root()?;
    let repo = root.path().join("project");
    fs::create_dir(&repo)?;
    let log = root.path().join("claude-args.log");
    let wrapper = root.path().join("claude-wrapper");
    executable_script(
        &wrapper,
        &format!(
            "#!/bin/sh\nprintf '%s\\n' \"$@\" >> '{}'\ntrap 'exit 0' TERM HUP INT\nwhile :; do sleep 1; done\n",
            log.display()
        ),
    )?;
    let mut preferences = Preferences::default();
    preferences.presets.get_mut("claude").unwrap().executable = wrapper.display().to_string();
    let mut core = Workspace::open(root.path())?;
    let project = core.store.add_project(&repo)?;
    core.store.save_preferences(&preferences)?;
    let scope = Scope {
        project,
        worktree: None,
    };
    core.select(scope.clone())?;
    let id = core
        .start(
            scope.clone(),
            Launch {
                preset: "claude".into(),
                ..Launch::default()
            },
        )?
        .focus
        .context("Claude did not open")?;
    let native = core
        .store
        .session(&id)?
        .native_id
        .context("Claude did not record a native ID")?;
    let initial_log = wait_for_text(&log, &native)?;
    assert!(
        initial_log.lines().any(|line| line == "--session-id"),
        "{initial_log}"
    );
    let layout_before = serde_json::to_value(core.store.layout(&scope.project, None)?)?;
    core.shutdown()?;

    let mut core = Workspace::open(root.path())?;
    let session = core.store.session(&id)?;
    assert_eq!(session.status, "exited");
    assert!(session.resume_pending);
    assert_eq!(session.native_id.as_deref(), Some(native.as_str()));
    let startup = core.startup()?;
    assert_eq!(
        startup.workspace.as_ref().map(|(opened, _)| opened),
        Some(&scope)
    );
    let update = core.continue_pending(&scope)?;
    assert!(update.frames.iter().any(|(frame_id, _)| frame_id == &id));
    let log_text = wait_for_text(&log, "--resume")?;
    assert!(
        log_text.lines().any(|line| line == "--resume"),
        "{log_text}"
    );
    assert!(
        log_text
            .lines()
            .filter(|line| *line == native.as_str())
            .count()
            >= 2,
        "{log_text}"
    );
    assert!(!log_text.contains("--continue"), "{log_text}");
    let session = core.store.session(&id)?;
    assert_eq!(session.status, "running");
    assert!(!session.resume_pending);
    assert_eq!(session.native_id.as_deref(), Some(native.as_str()));
    assert_eq!(
        serde_json::to_value(core.store.layout(&scope.project, None)?)?,
        layout_before
    );
    core.shutdown()
}

#[test]
fn agent_without_native_id_fails_visibly_and_keeps_snapshot() -> Result<()> {
    let root = root()?;
    let repo = root.path().join("project");
    fs::create_dir(&repo)?;
    let log = root.path().join("claude-args.log");
    let wrapper = root.path().join("claude-wrapper");
    executable_script(
        &wrapper,
        &format!(
            "#!/bin/sh\nprintf '%s\\n' \"$@\" >> '{}'\ntrap 'exit 0' TERM HUP INT\nwhile :; do sleep 1; done\n",
            log.display()
        ),
    )?;
    let mut preferences = Preferences::default();
    preferences.presets.get_mut("claude").unwrap().executable = wrapper.display().to_string();
    let mut core = Workspace::open(root.path())?;
    let project = core.store.add_project(&repo)?;
    core.store.save_preferences(&preferences)?;
    let scope = Scope {
        project,
        worktree: None,
    };
    core.select(scope.clone())?;
    let id = core
        .start(
            scope.clone(),
            Launch {
                preset: "claude".into(),
                ..Launch::default()
            },
        )?
        .focus
        .context("Claude did not open")?;
    let session = core.store.session(&id)?;
    let native = session.native_id.clone().context("missing assigned ID")?;
    wait_for_text(&log, &native)?;
    core.store.session_notes(&id, &session.title, "", "", "")?;
    assert_eq!(core.store.session(&id)?.native_id, None);
    core.shutdown()?;
    let invocations = fs::read_to_string(&log)?
        .lines()
        .filter(|line| *line == native)
        .count();

    let mut core = Workspace::open(root.path())?;
    assert!(core.store.session(&id)?.resume_pending);
    let update = core.continue_pending(&scope)?;
    let session = core.store.session(&id)?;
    assert_eq!(session.status, "error");
    assert!(!session.resume_pending);
    assert!(
        session
            .error
            .as_deref()
            .is_some_and(|error| error.contains("native session ID")),
        "{:?}",
        session.error
    );
    assert!(
        update
            .message
            .as_deref()
            .is_some_and(|message| message.contains("Could not continue")),
        "{:?}",
        update.message
    );
    assert!(!core.terminals.live.contains_key(&id));
    assert!(core.store.snapshot(&id)?.is_some());
    assert!(
        core.store
            .layout(&scope.project, None)?
            .all_tabs()
            .iter()
            .any(|tab| tab.root.ids().any(|session| session == id))
    );
    let after = fs::read_to_string(&log)?
        .lines()
        .filter(|line| *line == native)
        .count();
    assert_eq!(after, invocations, "A fresh conversation was launched");
    core.shutdown()
}

#[test]
fn crash_recovery_marks_running_sessions_pending_and_restores_concurrent_panes() -> Result<()> {
    let root = root()?;
    let repo = root.path().canonicalize()?.join("project");
    fs::create_dir(&repo)?;
    let store = Store::open(root.path())?;
    let project = store.add_project(&repo)?;
    let mut preferences = Preferences::default();
    preferences.presets.get_mut("custom").unwrap().executable = "/bin/sh".into();
    store.save_preferences(&preferences)?;
    let mut layout = Layout::default();
    let mut ids = Vec::new();
    for index in 0..2 {
        let id = format!("crashed-{index}");
        let session = crate::domain::Session {
            id: id.clone(),
            project_id: project.clone(),
            title: format!("Custom {index}"),
            preset: "custom".into(),
            command: Some("printf 'CRASH_RECOVERED\\n'; sleep 30".into()),
            cwd: repo.clone(),
            worktree: None,
            status: "running".into(),
            exit_code: None,
            task_id: None,
            native_id: None,
            native_provider: None,
            is_agent_session: false,
            archived: false,
            pinned: false,
            unread: false,
            notes: String::new(),
            next_action: String::new(),
            error: None,
            last_used: String::new(),
            last_cwd: None,
            resume_pending: false,
            transport: "terminal".into(),
        };
        store.insert_session(&session, None, None)?;
        layout.add(&id, None);
        ids.push(id);
    }
    store.save_layout(&project, None, &layout)?;
    store.shutdown()?;

    let mut core = Workspace::open(root.path())?;
    for id in &ids {
        let session = core.store.session(id)?;
        assert_eq!(session.status, "exited");
        assert!(session.resume_pending);
        assert_eq!(session.error, None);
    }
    let scope = Scope {
        project,
        worktree: None,
    };
    let update = core.continue_pending(&scope)?;
    for id in &ids {
        let session = core.store.session(id)?;
        assert_eq!(session.status, "running");
        assert!(!session.resume_pending);
        assert!(core.terminals.live.contains_key(id));
        assert!(update.frames.iter().any(|(frame_id, _)| frame_id == id));
    }
    assert_eq!(core.terminals.live.len(), 2);
    core.shutdown()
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

#[test]
fn closing_tab_removes_every_pane_and_activates_remaining_tab() {
    let mut layout = Layout::default();
    layout.add("shell", None);
    layout.add("agent", Some(Direction::Horizontal));
    layout.add("history", None);
    let tabs = layout.all_tabs();
    let closed = tabs
        .iter()
        .find(|tab| tab.root.ids().any(|id| id == "shell"))
        .unwrap()
        .id
        .clone();
    let remaining = tabs
        .iter()
        .find(|tab| tab.root.ids().any(|id| id == "history"))
        .unwrap()
        .id
        .clone();
    layout.activate(&closed);
    layout.retain(|id| id != "shell" && id != "agent");
    assert_eq!(layout.focus.as_deref(), Some("history"));
    let tabs = layout.all_tabs();
    assert_eq!(tabs.len(), 1);
    assert_eq!(tabs[0].id, remaining);
    assert_eq!(tabs[0].root.ids().collect::<Vec<_>>(), ["history"]);
}

const FAKE_ACP: &str = r##"import json, sys
log_path = sys.argv[1]
def log(obj):
    with open(log_path, "a", encoding="utf-8") as f:
        f.write(json.dumps(obj) + "\n")
def send(obj):
    sys.stdout.write(json.dumps(obj) + "\n")
    sys.stdout.flush()
state = {"session": None, "prompt_id": None, "perm_id": None, "turn": 0}
for line in sys.stdin:
    line = line.strip()
    if not line:
        continue
    try:
        msg = json.loads(line)
    except Exception:
        continue
    log(msg)
    method = msg.get("method")
    mid = msg.get("id")
    params = msg.get("params") or {}
    if method is None:
        if mid is not None and mid == state["perm_id"]:
            state["perm_id"] = None
            send({"jsonrpc":"2.0","method":"session/update","params":{"sessionId":state["session"],"update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"Permission granted. Done."}}}})
            send({"jsonrpc":"2.0","method":"session/update","params":{"sessionId":state["session"],"update":{"sessionUpdate":"tool_call_update","toolCallId":"tool-1","status":"completed","content":[{"type":"content","content":{"type":"text","text":"tool finished"}}]}}})
            if state["prompt_id"] is not None:
                send({"jsonrpc":"2.0","id":state["prompt_id"],"result":{"stopReason":"end_turn"}})
                state["prompt_id"] = None
        continue
    if method == "initialize":
        send({"jsonrpc":"2.0","id":mid,"result":{"protocolVersion":1,"agentCapabilities":{"loadSession":True},"authMethods":[]}})
    elif method == "session/new":
        state["session"] = "ses_fake_1"
        send({"jsonrpc":"2.0","id":mid,"result":{"sessionId":"ses_fake_1","configOptions":[{"id":"model","name":"Model","category":"model","type":"select","currentValue":"m1","options":[{"value":"m1","name":"Model One"},{"value":"m2","name":"Model Two"}]}],"modes":{"currentModeId":"build","availableModes":[{"id":"plan","name":"Plan"},{"id":"build","name":"Build"}]}}})
    elif method == "session/load":
        send({"jsonrpc":"2.0","method":"session/update","params":{"sessionId":params.get("sessionId"),"update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"REPLAY_SHOULD_NOT_APPEAR"}}}})
        state["session"] = params.get("sessionId") or "ses_fake_1"
        send({"jsonrpc":"2.0","id":mid,"result":{"sessionId":state["session"],"configOptions":[{"id":"model","name":"Model","category":"model","type":"select","currentValue":"m2","options":[{"value":"m1","name":"Model One"},{"value":"m2","name":"Model Two"}]}],"modes":{"currentModeId":"build","availableModes":[{"id":"plan","name":"Plan"},{"id":"build","name":"Build"}]}}})
    elif method == "session/prompt":
        text = ""
        for block in params.get("prompt", []):
            if block.get("type") == "text":
                text = text + block.get("text", "")
        state["prompt_id"] = mid
        state["turn"] = state["turn"] + 1
        if "CANCEL" in text:
            send({"jsonrpc":"2.0","method":"session/update","params":{"sessionId":state["session"],"update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"working..."}}}})
            continue
        if "FAIL_" in text:
            counts = state.get("fail_counts") or {}
            count = counts.get(text, 0)
            counts[text] = count + 1
            state["fail_counts"] = counts
            if "FAIL_ALWAYS" in text or count == 0:
                state["prompt_id"] = None
                send({"jsonrpc":"2.0","id":mid,"error":{"code":-32000,"message":"simulated turn failure"}})
                continue
        send({"jsonrpc":"2.0","method":"session/update","params":{"sessionId":state["session"],"update":{"sessionUpdate":"agent_thought_chunk","content":{"type":"text","text":"Thinking "}}}})
        send({"jsonrpc":"2.0","method":"session/update","params":{"sessionId":state["session"],"update":{"sessionUpdate":"agent_thought_chunk","content":{"type":"text","text":"about it"}}}})
        send({"jsonrpc":"2.0","method":"session/update","params":{"sessionId":state["session"],"update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"Echo: "}}}})
        send({"jsonrpc":"2.0","method":"session/update","params":{"sessionId":state["session"],"update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":text}}}})
        send({"jsonrpc":"2.0","method":"session/update","params":{"sessionId":state["session"],"update":{"sessionUpdate":"tool_call","toolCallId":"tool-1","title":"Run check","kind":"execute","status":"in_progress","rawInput":{"command":"echo ok"},"content":[{"type":"content","content":{"type":"text","text":"started"}}]}}})
        send({"jsonrpc":"2.0","method":"session/update","params":{"sessionId":state["session"],"update":{"sessionUpdate":"plan","entries":[{"content":"Inspect","priority":"high","status":"completed"},{"content":"Apply","priority":"medium","status":"in_progress"}]}}})
        send({"jsonrpc":"2.0","method":"session/update","params":{"sessionId":state["session"],"update":{"sessionUpdate":"available_commands_update","availableCommands":[{"name":"review","description":"Review changes","input":{"hint":"path"}}]}}})
        state["perm_id"] = 700 + state["turn"]
        send({"jsonrpc":"2.0","id":state["perm_id"],"method":"session/request_permission","params":{"sessionId":state["session"],"toolCall":{"toolCallId":"tool-1","title":"Run check","kind":"execute","status":"pending"},"options":[{"optionId":"once","name":"Allow once","kind":"allow_once"},{"optionId":"reject","name":"Reject","kind":"reject_once"}]}})
    elif method == "session/set_config_option":
        send({"jsonrpc":"2.0","id":mid,"result":{}})
    elif method == "session/set_mode":
        send({"jsonrpc":"2.0","id":mid,"result":{}})
    elif method == "session/cancel":
        send({"jsonrpc":"2.0","method":"session/update","params":{"sessionId":state["session"],"update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":" (cancelled)"}}}})
        if state["prompt_id"] is not None:
            send({"jsonrpc":"2.0","id":state["prompt_id"],"result":{"stopReason":"cancelled"}})
            state["prompt_id"] = None
    else:
        if mid is not None:
            send({"jsonrpc":"2.0","id":mid,"error":{"code":-32601,"message":"Unknown method"}})
"##;

fn fake_acp(root: &Path) -> Result<(PathBuf, PathBuf)> {
    let script = root.join("fake_acp.py");
    let log = root.join("fake_acp.log");
    fs::write(&script, FAKE_ACP)?;
    Ok((script, log))
}

fn configure_fake_chat(core: &Workspace, script: &Path, log: &Path) -> Result<()> {
    let mut preferences = core.store.preferences()?;
    preferences.chat_agents.insert(
        "opencode".into(),
        LaunchConfig {
            executable: "/usr/bin/python3".into(),
            args: vec![script.display().to_string(), log.display().to_string()],
        },
    );
    core.store.save_preferences(&preferences)
}

fn chat_scope(core: &mut Workspace, root: &Path) -> Result<Scope> {
    let repo = root.join("repo");
    fs::create_dir_all(&repo)?;
    let project = core.store.add_project(&repo)?;
    Ok(Scope {
        project,
        worktree: None,
    })
}

fn wait_chat(
    core: &mut Workspace,
    id: &str,
    mut predicate: impl FnMut(&ChatThread) -> bool,
) -> Result<ChatThread> {
    let until = Instant::now() + Duration::from_secs(8);
    loop {
        core.tick()?;
        if let Some(thread) = core.chat_snapshot(id)
            && predicate(&thread)
        {
            return Ok(thread);
        }
        anyhow::ensure!(
            Instant::now() < until,
            "Timed out waiting for chat condition; snapshot: {:?}",
            core.chat_snapshot(id).map(|thread| (
                thread.status,
                thread.entries.len(),
                thread.pending_permission.is_some()
            ))
        );
        thread::sleep(Duration::from_millis(15));
    }
}

fn wait_log(path: &Path, predicate: impl Fn(&serde_json::Value) -> bool) -> Result<()> {
    let until = Instant::now() + Duration::from_secs(8);
    loop {
        if let Ok(text) = fs::read_to_string(path)
            && text
                .lines()
                .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
                .any(|value| predicate(&value))
        {
            return Ok(());
        }
        anyhow::ensure!(
            Instant::now() < until,
            "Timed out waiting for a logged ACP message in {}",
            path.display()
        );
        thread::sleep(Duration::from_millis(15));
    }
}

#[test]
fn agent_chat_streams_permissions_config_cancel_and_tasks() -> Result<()> {
    let root = root()?;
    let (script, log) = fake_acp(root.path())?;
    let mut core = Workspace::open(root.path())?;
    let scope = chat_scope(&mut core, root.path())?;
    configure_fake_chat(&core, &script, &log)?;
    let task_id = core.store.save_task(&Task {
        id: String::new(),
        project_id: scope.project.clone(),
        title: "Ship native chat".into(),
        description: "Use **ACP** for every agent".into(),
        status: "Todo".into(),
        priority: "High".into(),
        assignee: "Unassigned".into(),
        label: "chat".into(),
        due_date: String::new(),
        blocked: false,
        block_reason: String::new(),
        next_action: "Run the chat".into(),
    })?;
    let update = core.start(
        scope.clone(),
        Launch {
            preset: "opencode".into(),
            transport: "chat".into(),
            task: Some(task_id.clone()),
            prompt: Some("extra context".into()),
            ..Launch::default()
        },
    )?;
    let id = update
        .focus
        .clone()
        .context("chat session was not focused")?;
    let started = update
        .chats
        .first()
        .context("chat thread missing")?
        .1
        .clone();
    assert_eq!(started.status, ChatStatus::Connecting);
    let session = core.store.session(&id)?;
    assert!(session.is_chat());
    assert_eq!(session.task_id.as_deref(), Some(task_id.as_str()));
    assert_eq!(session.title, "OpenCode");

    let pending = wait_chat(&mut core, &id, |thread| thread.pending_permission.is_some())?;
    assert_eq!(pending.status, ChatStatus::Attention);
    let first_user = pending
        .entries
        .iter()
        .find(|entry| entry.role == ChatRole::User)
        .context("initial task prompt missing")?;
    assert!(first_user.text.contains("Work on Orbit task ORB-1"));
    assert!(first_user.text.contains("Use **ACP** for every agent"));
    assert!(first_user.text.contains("extra context"));
    let thought = pending
        .entries
        .iter()
        .find(|entry| entry.role == ChatRole::Thought)
        .context("thought missing")?;
    assert_eq!(thought.text, "Thinking about it");
    let agent = pending
        .entries
        .iter()
        .find(|entry| entry.role == ChatRole::Agent)
        .context("agent message missing")?;
    assert!(agent.text.starts_with("Echo: "));
    assert!(agent.text.contains("Ship native chat"));
    let tool = pending
        .entries
        .iter()
        .find_map(|entry| entry.tool.as_ref())
        .context("tool call missing")?;
    assert_eq!(tool.status, "in_progress");
    assert_eq!(tool.kind, "execute");
    assert_eq!(pending.plan.len(), 2);
    assert_eq!(pending.commands[0].name, "review");
    assert_eq!(
        pending
            .config_options
            .iter()
            .find(|option| option.is_model())
            .map(|option| option.choices.len()),
        Some(2)
    );
    assert_eq!(pending.modes.len(), 2);
    assert_eq!(pending.mode.as_deref(), Some("build"));
    assert_eq!(pending.native_id.as_deref(), Some("ses_fake_1"));
    assert_eq!(
        core.store.session(&id)?.native_id.as_deref(),
        Some("ses_fake_1")
    );
    let detail = core.store.task_detail(&task_id)?;
    assert!(
        detail
            .activity
            .iter()
            .any(|(text, _)| text.contains("Started OpenCode")),
        "{:?}",
        detail.activity
    );

    let permission = pending.pending_permission.clone().unwrap();
    core.respond_chat_permission(&id, permission.request_id.clone(), Some("once".into()))?;
    let ready = wait_chat(&mut core, &id, |thread| {
        thread.status == ChatStatus::Ready && thread.pending_permission.is_none()
    })?;
    let last_agent = ready
        .entries
        .iter()
        .rev()
        .find(|entry| entry.role == ChatRole::Agent)
        .context("final agent message missing")?;
    assert!(last_agent.text.contains("Permission granted. Done."));
    let tool = ready
        .entries
        .iter()
        .find_map(|entry| entry.tool.as_ref())
        .context("tool call missing")?;
    assert_eq!(tool.status, "completed");
    wait_log(&log, |value| {
        value.get("method").is_none()
            && value["result"]["outcome"]["outcome"] == "selected"
            && value["result"]["outcome"]["optionId"] == "once"
    })?;

    core.set_chat_config(&id, "model", "m2")?;
    wait_log(&log, |value| {
        value["method"] == "session/set_config_option" && value["params"]["value"] == "m2"
    })?;
    let configured = wait_chat(&mut core, &id, |thread| {
        thread
            .config_options
            .iter()
            .find(|option| option.is_model())
            .is_some_and(|option| option.current_value == "m2")
    })?;
    assert_eq!(
        configured
            .config_options
            .iter()
            .find(|option| option.is_model())
            .unwrap()
            .current_value,
        "m2"
    );
    core.set_chat_mode(&id, "plan")?;
    wait_log(&log, |value| {
        value["method"] == "session/set_mode" && value["params"]["modeId"] == "plan"
    })?;
    let planned = wait_chat(&mut core, &id, |thread| {
        thread.mode.as_deref() == Some("plan")
    })?;
    assert_eq!(planned.active_mode_name().as_deref(), Some("Plan"));

    let sent = core.send_chat(&id, "CANCEL turn")?;
    assert_eq!(sent.chats[0].1.status, ChatStatus::Working);
    core.cancel_chat(&id)?;
    let cancelled = wait_chat(&mut core, &id, |thread| {
        thread.status == ChatStatus::Ready && !thread.cancelling
    })?;
    assert!(
        cancelled
            .entries
            .iter()
            .any(|entry| entry.text.contains("(cancelled)")),
        "{:?}",
        cancelled
            .entries
            .iter()
            .map(|entry| &entry.text)
            .collect::<Vec<_>>()
    );
    wait_log(&log, |value| value["method"] == "session/cancel")?;

    let busy = match core.start(
        scope.clone(),
        Launch {
            preset: "opencode".into(),
            transport: "chat".into(),
            ..Launch::default()
        },
    ) {
        Ok(_) => anyhow::bail!("concurrent chat launch should warn"),
        Err(error) => error,
    };
    assert!(
        busy.to_string().starts_with("Another Agent Session"),
        "{busy}"
    );
    let concurrent = core.start(
        scope.clone(),
        Launch {
            preset: "opencode".into(),
            transport: "chat".into(),
            concurrent: true,
            ..Launch::default()
        },
    )?;
    let second = concurrent.focus.context("concurrent chat missing")?;
    assert_ne!(second, id);
    core.stop(&second)?;
    core.shutdown()
}

#[test]
fn agent_chat_persists_and_resumes_native_conversation() -> Result<()> {
    let root = root()?;
    let (script, log) = fake_acp(root.path())?;
    let mut core = Workspace::open(root.path())?;
    let scope = chat_scope(&mut core, root.path())?;
    configure_fake_chat(&core, &script, &log)?;
    let id = core
        .start(
            scope.clone(),
            Launch {
                preset: "opencode".into(),
                transport: "chat".into(),
                prompt: Some("hello".into()),
                ..Launch::default()
            },
        )?
        .focus
        .context("chat session missing")?;
    let pending = wait_chat(&mut core, &id, |thread| thread.pending_permission.is_some())?;
    let permission = pending.pending_permission.clone().unwrap();
    core.respond_chat_permission(&id, permission.request_id, Some("once".into()))?;
    let ready = wait_chat(&mut core, &id, |thread| {
        thread.status == ChatStatus::Ready && thread.pending_permission.is_none()
    })?;
    let entry_count = ready.entries.len();
    let persisted = core
        .store
        .chat_thread(&id)?
        .context("chat transcript was not persisted")?;
    assert_eq!(persisted.entries.len(), entry_count);
    let native = core
        .store
        .session(&id)?
        .native_id
        .context("native chat id missing")?;
    assert_eq!(native, "ses_fake_1");
    let before = persisted.entries.clone();
    core.shutdown()?;

    let mut core = Workspace::open(root.path())?;
    let session = core.store.session(&id)?;
    assert_eq!(session.status, "exited");
    assert!(session.resume_pending);
    assert!(session.is_chat());
    assert_eq!(
        core.store
            .chat_thread(&id)?
            .map(|thread| thread.entries.len()),
        Some(entry_count)
    );
    let reopened = core.show_session(&id)?;
    assert_eq!(reopened.focus.as_deref(), Some(id.as_str()));
    assert_eq!(
        reopened.chats.first().map(|(_, thread)| thread.status),
        Some(ChatStatus::Connecting)
    );
    let resumed = wait_chat(&mut core, &id, |thread| thread.status == ChatStatus::Ready)?;
    assert_eq!(resumed.native_id.as_deref(), Some(native.as_str()));
    assert_eq!(resumed.entries.len(), entry_count);
    for (old, new) in before.iter().zip(resumed.entries.iter()) {
        assert_eq!(old.id, new.id);
        assert_eq!(old.text, new.text);
    }
    assert!(
        !resumed
            .entries
            .iter()
            .any(|entry| entry.text.contains("REPLAY_SHOULD_NOT_APPEAR"))
    );
    assert_eq!(
        resumed
            .config_options
            .iter()
            .find(|option| option.is_model())
            .map(|option| option.current_value.as_str()),
        Some("m2")
    );
    assert_eq!(core.store.session(&id)?.status, "running");
    wait_log(&log, |value| {
        value["method"] == "session/load" && value["params"]["sessionId"] == native
    })?;
    core.shutdown()
}

#[test]
#[ignore = "requires the locally installed OpenCode CLI"]
fn real_opencode_acp_handshake_when_installed() -> Result<()> {
    if agent::resolve("opencode").is_none() {
        return Ok(());
    }
    let root = root()?;
    let mut core = Workspace::open(root.path())?;
    let scope = chat_scope(&mut core, root.path())?;
    let id = core
        .start(
            scope,
            Launch {
                preset: "opencode".into(),
                transport: "chat".into(),
                ..Launch::default()
            },
        )?
        .focus
        .context("chat session missing")?;
    let ready = wait_chat(&mut core, &id, |thread| {
        matches!(thread.status, ChatStatus::Ready | ChatStatus::Error)
    })?;
    assert_eq!(ready.status, ChatStatus::Ready, "{:?}", ready.error);
    assert!(
        ready
            .native_id
            .as_deref()
            .is_some_and(|id| id.starts_with("ses_")),
        "{:?}",
        ready.native_id
    );
    assert!(
        !ready.config_options.is_empty(),
        "model/config options missing"
    );
    core.shutdown()
}

#[test]
#[ignore = "requires the locally installed Antigravity CLI"]
fn real_antigravity_acp_handshake_when_installed() -> Result<()> {
    if agent::resolve("agy").is_none() {
        return Ok(());
    }
    let root = root()?;
    let mut core = Workspace::open(root.path())?;
    let scope = chat_scope(&mut core, root.path())?;
    let id = core
        .start(
            scope,
            Launch {
                preset: "antigravity".into(),
                transport: "chat".into(),
                ..Launch::default()
            },
        )?
        .focus
        .context("chat session missing")?;
    let ready = wait_chat(&mut core, &id, |thread| {
        matches!(thread.status, ChatStatus::Ready | ChatStatus::Error)
    })?;
    assert_eq!(ready.status, ChatStatus::Ready, "{:?}", ready.error);
    assert!(
        ready.native_id.is_some(),
        "Antigravity did not return a session id"
    );
    assert!(
        ready.config_options.iter().any(|option| option.is_model()),
        "Antigravity model options were not parsed from legacy models"
    );
    core.shutdown()
}

#[test]
fn agent_chat_reports_turn_errors_supports_retry_and_dismiss() -> Result<()> {
    let root = root()?;
    let (script, log) = fake_acp(root.path())?;
    let mut core = Workspace::open(root.path())?;
    let scope = chat_scope(&mut core, root.path())?;
    configure_fake_chat(&core, &script, &log)?;
    let id = core
        .start(
            scope,
            Launch {
                preset: "opencode".into(),
                transport: "chat".into(),
                ..Launch::default()
            },
        )?
        .focus
        .context("chat session missing")?;
    wait_chat(&mut core, &id, |thread| thread.status == ChatStatus::Ready)?;
    let sent = core.send_chat(&id, "FAIL_ONCE please")?;
    assert_eq!(sent.chats[0].1.status, ChatStatus::Working);
    let failed = wait_chat(&mut core, &id, |thread| {
        thread.status == ChatStatus::Ready && thread.turn_error.is_some()
    })?;
    assert_eq!(failed.turn_error.as_deref(), Some("simulated turn failure"));
    assert!(failed.pending_permission.is_none());

    let retried = core.retry_chat(&id)?;
    assert_eq!(retried.chats[0].1.status, ChatStatus::Working);
    assert!(retried.chats[0].1.turn_error.is_none());
    assert_eq!(
        retried.chats[0]
            .1
            .entries
            .iter()
            .filter(|entry| entry.role == ChatRole::User)
            .count(),
        1
    );
    let pending = wait_chat(&mut core, &id, |thread| thread.pending_permission.is_some())?;
    let permission = pending.pending_permission.clone().unwrap();
    core.respond_chat_permission(&id, permission.request_id, Some("once".into()))?;
    let completed = wait_chat(&mut core, &id, |thread| {
        thread.status == ChatStatus::Ready && thread.pending_permission.is_none()
    })?;
    assert!(completed.turn_error.is_none());
    assert!(
        completed.entries.iter().any(|entry| {
            entry.role == ChatRole::Agent && entry.text.contains("Echo: FAIL_ONCE please")
        }),
        "{:?}",
        completed
            .entries
            .iter()
            .map(|entry| (&entry.role, &entry.text))
            .collect::<Vec<_>>()
    );
    let log_text = fs::read_to_string(&log)?;
    let prompt_count = log_text
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .filter(|value| {
            value["method"] == "session/prompt"
                && value["params"]["prompt"][0]["text"]
                    .as_str()
                    .is_some_and(|text| text.contains("FAIL_ONCE"))
        })
        .count();
    assert_eq!(prompt_count, 2);

    core.send_chat(&id, "FAIL_ALWAYS")?;
    let failed_again = wait_chat(&mut core, &id, |thread| {
        thread.status == ChatStatus::Ready && thread.turn_error.is_some()
    })?;
    assert_eq!(
        failed_again.turn_error.as_deref(),
        Some("simulated turn failure")
    );
    let cleared = core.clear_chat_turn_error(&id)?;
    assert!(cleared.chats[0].1.turn_error.is_none());
    core.shutdown()
}
