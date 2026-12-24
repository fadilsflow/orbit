use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use anyhow::{Context, Result, ensure};
use uuid::Uuid;

use crate::{
    agent,
    domain::*,
    git,
    layout::{Direction, Layout},
    store::{self, Store},
    terminal::{self, Frame, Screen, Terminal, Terminals},
};

#[derive(Default)]
pub struct Data {
    pub projects: Vec<Project>,
    pub sessions: Vec<Session>,
    pub tasks: Vec<Task>,
    pub workflows: Vec<Workflow>,
    pub commands: Vec<QuickCommand>,
    pub preferences: Preferences,
    pub providers: HashMap<String, Option<PathBuf>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Scope {
    pub project: String,
    pub worktree: Option<PathBuf>,
}

#[derive(Default)]
pub struct Update {
    pub data: Option<Data>,
    pub workspace: Option<(Scope, Layout)>,
    pub git: Option<(Scope, git::Status)>,
    pub frames: Vec<(String, Frame)>,
    pub agents: Option<HashMap<String, (String, Option<String>)>>,
    pub detail: Option<(String, TaskDetail)>,
    pub selected_task: Option<String>,
    pub diff: Option<(String, String)>,
    pub preview: Option<(String, String, String, String, bool)>,
    pub committed: bool,
    pub focus: Option<String>,
    pub exits: Vec<String>,
    pub cleared_history: bool,
    pub reset_scope: bool,
    pub message: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Launch {
    pub preset: String,
    pub title: Option<String>,
    pub custom: Option<String>,
    pub task: Option<String>,
    pub prompt: Option<String>,
    pub parent: Option<String>,
    pub direction: Option<Direction>,
    pub concurrent: bool,
    pub picker: bool,
}

type AgentEvents = Vec<(String, agent::hooks::Event)>;

#[derive(Clone, Copy)]
pub enum RetireSession {
    Archive,
    Delete,
}

pub struct Workspace {
    pub store: Store,
    pub terminals: Terminals,
    last_checkpoint: Instant,
    last_process_scan: Instant,
    observed: HashMap<String, (String, Option<String>)>,
    shutting_down: bool,
    hook_files: HashMap<String, agent::hooks::Events>,
    monitor: Option<std::sync::mpsc::Receiver<Result<AgentEvents>>>,
    opencode_before: HashMap<String, HashSet<String>>,
    provider_notes: Vec<String>,
    retiring: HashMap<String, RetireSession>,
}

impl Workspace {
    pub fn open(root: &Path) -> Result<Self> {
        let store = Store::open_for_runtime(root)?;
        if let Err(error) = store.finish_interrupted() {
            store.shutdown()?;
            return Err(error);
        }
        Ok(Self {
            store,
            terminals: Terminals::default(),
            last_checkpoint: Instant::now(),
            last_process_scan: Instant::now(),
            observed: HashMap::new(),
            shutting_down: false,
            hook_files: HashMap::new(),
            monitor: None,
            opencode_before: HashMap::new(),
            provider_notes: Vec::new(),
            retiring: HashMap::new(),
        })
    }

    pub fn data(&self) -> Result<Data> {
        let preferences = self.store.preferences()?;
        let providers = PRESETS
            .into_iter()
            .filter(|(key, _)| agent::is_provider(key))
            .map(|(key, _)| {
                let binary = agent::executable(&preferences, key);
                (key.into(), agent::resolve(&binary))
            })
            .collect();
        Ok(Data {
            projects: self.store.projects()?,
            sessions: self.store.sessions()?,
            tasks: self.store.tasks()?,
            workflows: self.store.workflows()?,
            commands: self.store.commands()?,
            preferences,
            providers,
        })
    }

    pub fn startup(&mut self) -> Result<Update> {
        let data = self.data()?;
        let project = data
            .preferences
            .active_project_id
            .as_ref()
            .and_then(|id| {
                data.projects
                    .iter()
                    .find(|project| project.id == *id && !project.archived)
            })
            .or_else(|| data.projects.iter().find(|project| !project.archived));
        let mut update = Update::default();
        if let Some(project) = project {
            let scope =
                Scope {
                    project: project.id.clone(),
                    worktree: data.preferences.active_worktree_path.clone().filter(|_| {
                        data.preferences.active_project_id.as_ref() == Some(&project.id)
                    }),
                };
            update = self.load_scope(scope)?;
        }
        update.data = Some(data);
        Ok(update)
    }

    pub fn delete_project(&mut self, id: &str) -> Result<Update> {
        let active: Vec<_> = self
            .store
            .sessions()?
            .into_iter()
            .filter(|session| {
                session.project_id == id && self.terminals.live.contains_key(&session.id)
            })
            .map(|session| session.id)
            .collect();
        if !active.is_empty() {
            let processes = agent::processes()?;
            for session in &active {
                if let Some(terminal) = self.terminals.live.get_mut(session) {
                    terminal.refresh_process(&processes);
                    terminal.stop()?;
                }
            }
            let deadline = Instant::now() + Duration::from_secs(2);
            while active
                .iter()
                .any(|session| self.terminals.live.contains_key(session))
                && Instant::now() < deadline
            {
                self.tick()?;
                std::thread::sleep(Duration::from_millis(12));
            }
            ensure!(
                active
                    .iter()
                    .all(|session| !self.terminals.live.contains_key(session)),
                "Some terminals did not stop. Retry removing the project after they exit."
            );
        }
        self.store.delete_project(id)?;
        let sessions: HashSet<_> = self
            .store
            .sessions()?
            .into_iter()
            .map(|session| session.id)
            .collect();
        self.terminals
            .history
            .retain(|session, _| sessions.contains(session));
        let mut prefs = self.store.preferences()?;
        if prefs.active_project_id.as_deref() == Some(id) {
            prefs.active_project_id = None;
            prefs.active_worktree_path = None;
            self.store.save_preferences(&prefs)?;
        }
        let mut update = self.startup()?;
        update.reset_scope = update.workspace.is_none();
        Ok(update)
    }

    pub fn close_exited(&mut self, scope: Scope) -> Result<Update> {
        self.store.close_exited_layouts(&scope.project)?;
        self.load_scope(scope)
    }

    pub fn load_scope(&mut self, scope: Scope) -> Result<Update> {
        self.store.project(&scope.project)?;
        let layout = self
            .store
            .layout(&scope.project, scope.worktree.as_deref())?;
        let frames = self.layout_frames(&layout)?;
        Ok(Update {
            workspace: Some((scope, layout)),
            frames,
            ..Update::default()
        })
    }

    pub fn select(&mut self, scope: Scope) -> Result<Update> {
        ensure!(
            !self.store.project(&scope.project)?.archived,
            "Restore the archived project first"
        );
        let mut settings = self.store.preferences()?;
        settings.active_project_id = Some(scope.project.clone());
        settings.active_worktree_path = scope.worktree.clone();
        let mut update = self.load_scope(scope.clone())?;
        self.store.save_preferences(&settings)?;
        update.data = Some(self.data()?);
        let resumed = self.continue_pending(&scope)?;
        merge_update(&mut update, resumed);
        Ok(update)
    }

    pub fn save_layout(&mut self, scope: Scope, layout: Layout) -> Result<Update> {
        let owned: HashSet<_> = self
            .store
            .sessions()?
            .into_iter()
            .filter(|session| {
                session.project_id == scope.project
                    && session.worktree == scope.worktree
                    && !session.archived
            })
            .map(|session| session.id)
            .collect();
        let ids: Vec<_> = layout
            .all_tabs()
            .into_iter()
            .flat_map(|tab| tab.root.ids().map(str::to_owned).collect::<Vec<_>>())
            .collect();
        ensure!(
            ids.iter().all(|id| owned.contains(id))
                && ids.iter().collect::<HashSet<_>>().len() == ids.len(),
            "Layout contains a duplicate or out-of-scope session"
        );
        self.store
            .save_layout(&scope.project, scope.worktree.as_deref(), &layout)?;
        let frames = self.layout_frames(&layout)?;
        Ok(Update {
            frames,
            ..Update::default()
        })
    }

    fn layout_frames(&mut self, layout: &Layout) -> Result<Vec<(String, Frame)>> {
        let mut frames = Vec::new();
        if let Some(root) = &layout.root {
            for id in root.ids() {
                if let Some(screen) = self.screen(id)? {
                    frames.push((id.into(), screen.frame()));
                }
            }
        }
        Ok(frames)
    }

    fn screen(&mut self, id: &str) -> Result<Option<&mut Screen>> {
        if let Some(live) = self.terminals.live.get_mut(id) {
            return Ok(Some(&mut live.screen));
        }
        if !self.terminals.history.contains_key(id) {
            let Some(snapshot) = self.store.snapshot(id)? else {
                return Ok(None);
            };
            let size =
                terminal::geometry(snapshot.rows.unwrap_or(30), snapshot.cols.unwrap_or(100));
            if self.terminals.history.len() >= 16
                && let Some(cached) = self.terminals.history.keys().next().cloned()
            {
                self.terminals.history.remove(&cached);
            }
            self.terminals.history.insert(
                id.into(),
                Screen::new(Some(snapshot), self.store.preferences()?.scrollback, size),
            );
        }
        Ok(self.terminals.history.get_mut(id))
    }

    pub fn git(&self, scope: Scope) -> Result<Update> {
        let project = self.store.project(&scope.project)?;
        let status = git::status(&project, scope.worktree.as_deref())?;
        Ok(Update {
            git: Some((scope, status)),
            ..Update::default()
        })
    }

    pub fn show_session(&mut self, id: &str) -> Result<Update> {
        let session = self.store.session(id)?;
        ensure!(!session.archived, "Restore the archived session first");
        ensure!(
            !self.store.project(&session.project_id)?.archived,
            "Restore the archived project first"
        );
        let scope = Scope {
            project: session.project_id,
            worktree: session.worktree,
        };
        let mut settings = self.store.preferences()?;
        let mut layout = self
            .store
            .layout(&scope.project, scope.worktree.as_deref())?;
        layout.add(id, None);
        self.store
            .save_layout(&scope.project, scope.worktree.as_deref(), &layout)?;
        settings.active_project_id = Some(scope.project.clone());
        settings.active_worktree_path = scope.worktree.clone();
        self.store.save_preferences(&settings)?;
        self.store.mark_session_unread(id, false)?;
        let frames = self.layout_frames(&layout)?;
        Ok(Update {
            workspace: Some((scope, layout)),
            frames,
            focus: Some(id.into()),
            data: Some(self.data()?),
            ..Update::default()
        })
    }

    pub fn start(&mut self, scope: Scope, options: Launch) -> Result<Update> {
        let project = self.store.project(&scope.project)?;
        ensure!(!project.archived, "Restore the archived project first");
        let checkout = git::checkout(&project, scope.worktree.as_deref())?;
        let cwd = self.inherit(&scope, &checkout, options.parent.as_deref())?;
        let provider = agent::is_provider(&options.preset);
        if provider {
            self.concurrency(&cwd, None, options.concurrent)?;
        }
        let initial_prompt = if let Some(task_id) = &options.task {
            ensure!(provider, "Select an agent CLI to start a task");
            let task = self.store.task(task_id)?;
            ensure!(
                task.project_id == project.id,
                "Task belongs to another project"
            );
            let detail = self.store.task_detail(task_id)?;
            Some(task_prompt(&task, &detail, options.prompt.as_deref()))
        } else {
            options.prompt
        };
        let assigned =
            (options.preset == "claude" && !options.picker).then(|| Uuid::new_v4().to_string());
        let mode = if options.picker {
            agent::Mode::Picker
        } else {
            agent::Mode::Fresh {
                assigned: assigned.as_deref(),
                prompt: initial_prompt.as_deref(),
            }
        };
        let settings = self.store.preferences()?;
        let mut command = agent::launch(
            &settings,
            &options.preset,
            &cwd,
            options.custom.as_deref(),
            mode,
        )?;
        let is_agent_session = agent::is_provider(&options.preset);
        let title = options
            .title
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map_or_else(|| agent::label(&options.preset).to_owned(), str::to_owned);
        let session = Session {
            id: Uuid::new_v4().to_string(),
            project_id: project.id.clone(),
            title,
            preset: options.preset,
            command: options.custom,
            cwd,
            worktree: scope.worktree.clone(),
            status: "running".into(),
            exit_code: None,
            task_id: options.task,
            native_id: assigned.clone(),
            native_provider: None,
            is_agent_session,
            archived: false,
            pinned: false,
            unread: false,
            notes: String::new(),
            next_action: String::new(),
            error: None,
            last_used: now(),
            last_cwd: None,
            resume_pending: false,
        };
        let branch = git::branch(&checkout)?;
        let (events, warning) =
            agent::hooks::Events::prepare(&self.store.root, &mut command, &session.preset)?;
        let baseline = self.opencode_baseline(&settings, &session, false);
        let terminal = Terminal::spawn(
            command,
            None,
            settings.scrollback,
            terminal::geometry(32, 110),
            is_agent_session.then_some(session.preset.as_str()),
        )?;
        let mut layout = self
            .store
            .layout(&scope.project, scope.worktree.as_deref())?;
        if let Some(parent) = &options.parent {
            layout.open(parent);
        }
        layout.add(&session.id, options.direction);
        // Record the PTY and its layout in one database transaction. If this fails, dropping
        // the unpublished PTY tears down the child.
        let transaction = self.store.db.unchecked_transaction()?;
        self.store.insert_session(
            &session,
            branch.as_deref(),
            assigned.as_ref().map(|_| "assigned"),
        )?;
        self.store
            .save_layout(&scope.project, scope.worktree.as_deref(), &layout)?;
        if let Some(task) = &session.task_id {
            transaction.execute(
                "INSERT INTO task_activity VALUES (?1,?2,'session-started',?3,?4)",
                rusqlite::params![
                    Uuid::new_v4().to_string(),
                    task,
                    format!("Started {}", session.title),
                    now()
                ],
            )?;
        }
        transaction.commit()?;
        self.terminals.live.insert(session.id.clone(), terminal);
        self.hook_files.insert(session.id.clone(), events);
        if let Some(baseline) = baseline {
            self.opencode_before.insert(session.id.clone(), baseline);
        }

        let mut update = self.load_scope(scope)?;
        update.data = Some(self.data()?);
        update.focus = Some(session.id);
        update.message = warning;
        Ok(update)
    }

    fn inherit(&self, scope: &Scope, checkout: &Path, parent: Option<&str>) -> Result<PathBuf> {
        let Some(id) = parent else {
            return Ok(checkout.to_owned());
        };
        let session = self.store.session(id)?;
        ensure!(
            session.project_id == scope.project && session.worktree == scope.worktree,
            "Parent terminal belongs to another checkout"
        );
        if let Some(terminal) = self.terminals.live.get(id)
            && let Some(cwd) = agent::directory(terminal.pid)?
            && let Ok(path) = git::scoped_folder(checkout, &cwd)
        {
            return Ok(path);
        }
        Ok(checkout.to_owned())
    }

    fn concurrency(&self, cwd: &Path, except: Option<&str>, allow: bool) -> Result<()> {
        if !allow {
            let busy =
                self.store.sessions()?.iter().any(|s| {
                    s.cwd == cwd
                        && !s.archived
                        && Some(s.id.as_str()) != except
                        && self.terminals.live.get(&s.id).is_some_and(|term| {
                            agent::is_provider(&s.preset) || term.process.is_some()
                        })
                });
            ensure!(
                !busy,
                "Another Agent Session is running in this working directory. Confirm concurrent launch to proceed."
            );
        }
        Ok(())
    }

    pub fn restart(&mut self, id: &str, resume: bool, concurrent: bool) -> Result<Update> {
        self.continue_session(id, resume, concurrent, true)
    }

    /// Continues sessions that were live when Orbit last closed and belong to
    /// panes in this scope's persisted layout. Does not change tab focus or
    /// mark sessions unread.
    pub fn continue_pending(&mut self, scope: &Scope) -> Result<Update> {
        if !self.store.preferences()?.resume_sessions_on_launch {
            return Ok(Update::default());
        }
        let layout = self
            .store
            .layout(&scope.project, scope.worktree.as_deref())?;
        let pending: HashMap<_, _> = self
            .store
            .pending_sessions()?
            .into_iter()
            .filter(|session| {
                session.project_id == scope.project && session.worktree == scope.worktree
            })
            .map(|session| (session.id.clone(), session))
            .collect();
        let mut update = Update::default();
        let mut errors = Vec::new();
        let mut seen = HashSet::new();
        for id in layout
            .all_tabs()
            .into_iter()
            .flat_map(|tab| tab.root.ids().map(str::to_owned).collect::<Vec<_>>())
        {
            if !seen.insert(id.clone()) || self.terminals.live.contains_key(&id) {
                continue;
            }
            let Some(session) = pending.get(&id) else {
                continue;
            };
            match self.continue_session(&id, true, true, false) {
                Ok(part) => merge_update(&mut update, part),
                Err(error) => {
                    errors.push(format!("Could not continue {}: {error:#}", session.title))
                }
            }
        }
        if !errors.is_empty() {
            let joined = errors.join(" · ");
            update.message = Some(match update.message.take() {
                Some(message) => format!("{message} · {joined}"),
                None => joined,
            });
        }
        if update.data.is_none() && (!update.frames.is_empty() || update.message.is_some()) {
            update.data = Some(self.data()?);
        }
        Ok(update)
    }

    fn continue_session(
        &mut self,
        id: &str,
        resume: bool,
        concurrent: bool,
        focus: bool,
    ) -> Result<Update> {
        let session = self.store.session(id)?;
        let agent_session = session_is_agent(&session);
        if let Some(terminal) = self.terminals.live.get_mut(id) {
            if resume && agent_session {
                let provider = session
                    .native_provider
                    .as_deref()
                    .unwrap_or(&session.preset);
                if agent::is_provider(provider) {
                    terminal.resume_agent(provider);
                }
            }
            if focus {
                return self.show_session(id);
            }
            let frame = self
                .terminals
                .live
                .get_mut(id)
                .map(|terminal| terminal.screen.frame());
            return Ok(Update {
                data: Some(self.data()?),
                frames: frame.into_iter().map(|frame| (id.into(), frame)).collect(),
                ..Update::default()
            });
        }
        ensure!(!session.archived, "Restore the archived session first");
        let project = self.store.project(&session.project_id)?;
        ensure!(!project.archived, "Restore the archived project first");
        let checkout = match git::checkout(&project, session.worktree.as_deref()) {
            Ok(checkout) => checkout,
            Err(error) => return self.continue_failed(&session, error, focus),
        };
        let shell_continue = resume && !agent_session;
        let requested_cwd = if shell_continue {
            session
                .last_cwd
                .as_deref()
                .and_then(|cwd| git::scoped_folder(&checkout, cwd).ok())
                .unwrap_or_else(|| session.cwd.clone())
        } else {
            session.cwd.clone()
        };
        let cwd = match git::scoped_folder(&checkout, &requested_cwd) {
            Ok(cwd) => cwd,
            Err(error) => return self.continue_failed(&session, error, focus),
        };
        let preset = if resume && agent_session {
            session
                .native_provider
                .as_deref()
                .unwrap_or(&session.preset)
        } else {
            session.preset.as_str()
        };
        let agent_launch = if resume {
            agent_session
        } else {
            agent::is_provider(preset)
        };
        if agent_launch {
            self.concurrency(&cwd, Some(id), concurrent)?;
        }
        let result = (|| -> Result<_> {
            let settings = self.store.preferences()?;
            let mut assigned = None;
            let mode = if resume && agent_session {
                agent::Mode::Resume(
                    session
                        .native_id
                        .as_deref()
                        .context("Enter the provider's native session ID before resuming")?,
                )
            } else {
                if !resume && agent::is_provider(preset) {
                    assigned = (preset == "claude").then(|| Uuid::new_v4().to_string());
                }
                agent::Mode::Fresh {
                    assigned: assigned.as_deref(),
                    prompt: None,
                }
            };
            let mut command =
                agent::launch(&settings, preset, &cwd, session.command.as_deref(), mode)?;
            let snapshot = self.store.snapshot(id)?;
            let size = terminal::geometry(
                snapshot.as_ref().and_then(|snap| snap.rows).unwrap_or(32),
                snapshot.as_ref().and_then(|snap| snap.cols).unwrap_or(110),
            );
            let (events, warning) =
                agent::hooks::Events::prepare(&self.store.root, &mut command, preset)?;
            let baseline = self.opencode_baseline(&settings, &session, resume && agent_session);
            let terminal = Terminal::spawn(
                command,
                snapshot,
                settings.scrollback,
                size,
                agent::is_provider(preset).then_some(preset),
            )?;
            let tx = self.store.db.unchecked_transaction()?;
            self.store.session_status(id, "running", None, None)?;
            if !resume && agent::is_provider(preset) {
                tx.execute(
                    "UPDATE terminal_sessions SET native_session_id=?2,resume_id=?2,native_session_source=?3 WHERE id=?1",
                    rusqlite::params![id, assigned, assigned.as_ref().map(|_| "assigned")],
                )?;
            }
            tx.commit()?;
            Ok((terminal, events, baseline, warning))
        })();
        let (terminal, events, baseline, warning) = match result {
            Ok(value) => value,
            Err(error) => return self.continue_failed(&session, error, focus),
        };
        self.terminals.history.remove(id);
        self.terminals.live.insert(id.into(), terminal);
        self.hook_files.insert(id.into(), events);
        if let Some(baseline) = baseline {
            self.opencode_before.insert(id.into(), baseline);
        }
        if focus {
            let mut update = self.show_session(id)?;
            update.message = warning;
            Ok(update)
        } else {
            let frame = self
                .terminals
                .live
                .get_mut(id)
                .map(|terminal| terminal.screen.frame());
            Ok(Update {
                data: Some(self.data()?),
                frames: frame.into_iter().map(|frame| (id.into(), frame)).collect(),
                message: warning,
                ..Update::default()
            })
        }
    }

    fn continue_failed(
        &mut self,
        session: &Session,
        error: anyhow::Error,
        focus: bool,
    ) -> Result<Update> {
        let message = format!("{error:#}");
        self.store
            .session_status(&session.id, "error", None, Some(&message))?;
        let summary = format!("Could not continue {}: {message}", session.title);
        if focus {
            let mut update = self.show_session(&session.id)?;
            update.message = Some(summary);
            Ok(update)
        } else {
            Ok(Update {
                data: Some(self.data()?),
                message: Some(summary),
                ..Update::default()
            })
        }
    }

    pub fn input(&mut self, id: &str, bytes: Vec<u8>) -> Result<Update> {
        let active_provider = self
            .terminals
            .live
            .get(id)
            .and_then(|term| term.process.as_ref())
            .map(|(provider, _)| provider.clone());
        let term = self
            .terminals
            .live
            .get_mut(id)
            .context("The terminal has exited")?;
        term.input(bytes)?;
        if term.process.as_ref().map(|(provider, _)| provider) != active_provider.as_ref() {
            term.activity = None;
            term.activity_from_osc = false;
        }
        term.screen.scroll(isize::MIN);
        term.dirty = true;
        Ok(Update::default())
    }

    pub fn resize(&mut self, id: &str, rows: u16, cols: u16) -> Result<Update> {
        if let Some(term) = self.terminals.live.get_mut(id) {
            term.resize(rows, cols)?;
        }
        Ok(Update::default())
    }

    pub fn scroll(&mut self, id: &str, delta: isize) -> Result<Update> {
        let Some(screen) = self.screen(id)? else {
            return Ok(Update::default());
        };
        screen.scroll(delta);
        Ok(Update {
            frames: vec![(id.into(), screen.frame())],
            ..Update::default()
        })
    }

    pub fn search(&mut self, id: &str, text: &str) -> Result<Update> {
        let Some(screen) = self.screen(id)? else {
            return Ok(Update::default());
        };
        let message = if screen.search(text).is_some() {
            "Match found in terminal".into()
        } else {
            format!("No terminal matches for {text}")
        };
        Ok(Update {
            frames: vec![(id.into(), screen.frame())],
            message: Some(message),
            ..Update::default()
        })
    }

    pub fn stop(&mut self, id: &str) -> Result<Update> {
        if let Some(terminal) = self.terminals.live.get_mut(id) {
            let processes = agent::processes()?;
            terminal.refresh_process(&processes);
            terminal.stop()?;
        }
        Ok(Update::default())
    }

    pub fn retire_session(&mut self, id: &str, action: RetireSession) -> Result<Update> {
        if self.terminals.live.contains_key(id) {
            ensure!(
                !self.retiring.contains_key(id),
                "This session is already closing"
            );
            self.stop(id)?;
            self.retiring.insert(id.into(), action);
            return Ok(Update::default());
        }
        self.finish_retiring(id, action)?;
        Ok(Update {
            data: Some(self.data()?),
            exits: vec![id.into()],
            ..Update::default()
        })
    }

    fn finish_retiring(&mut self, id: &str, action: RetireSession) -> Result<()> {
        match action {
            RetireSession::Archive => self.store.archive_session(id, true),
            RetireSession::Delete => {
                self.store.delete_session(id)?;
                self.terminals.history.remove(id);
                Ok(())
            }
        }
    }

    pub fn tick(&mut self) -> Result<Update> {
        let mut update = Update::default();
        let checkpoint = self.last_checkpoint.elapsed() >= Duration::from_millis(1200);
        if checkpoint {
            self.last_checkpoint = Instant::now();
        }
        if !self.terminals.live.is_empty()
            && self.last_process_scan.elapsed() >= Duration::from_millis(500)
        {
            self.last_process_scan = Instant::now();
            let processes = agent::processes()?;
            let mut changed = false;
            for (id, term) in &mut self.terminals.live {
                term.refresh_process(&processes);
                if let Some((provider, _)) = &term.process {
                    changed |= self.store.observe_provider(id, provider)?;
                }
            }
            if self.observe(processes)? || changed {
                update.data = Some(self.data()?);
            }
            if !self.provider_notes.is_empty() {
                update.message = Some(std::mem::take(&mut self.provider_notes).join(" · "));
            }
        }
        let mut exited = Vec::new();
        for (id, term) in &mut self.terminals.live {
            let exit = term.tick()?;
            if let Some(result) = exit {
                exited.push((id.clone(), result));
            } else {
                if checkpoint && term.snapshot_dirty {
                    self.store.save_snapshot(id, &term.screen.snapshot())?;
                    term.snapshot_dirty = false;
                }
                if term.dirty {
                    term.dirty = false;
                    update.frames.push((id.clone(), term.screen.frame()));
                }
            }
        }
        for (id, result) in exited {
            let term = self.terminals.live.get_mut(&id).unwrap();
            let snapshot = term.screen.snapshot();
            if self.shutting_down {
                self.store.suspend_session(&id, &snapshot, None)?;
                self.terminals.live.remove(&id);
                self.hook_files.remove(&id);
                self.opencode_before.remove(&id);
                continue;
            }
            self.store.save_snapshot(&id, &snapshot)?;
            let session = self.store.session(&id)?;
            let tx = self.store.db.unchecked_transaction()?;
            let status = if result.error.is_some() {
                "error"
            } else {
                "exited"
            };
            self.store
                .session_status(&id, status, result.exit, result.error.as_deref())?;
            let scope = Scope {
                project: session.project_id,
                worktree: session.worktree,
            };
            store::detach(
                &tx,
                &scope.project,
                scope
                    .worktree
                    .as_deref()
                    .map(store::path_text)
                    .transpose()?
                    .unwrap_or(""),
                &id,
            )?;
            update.exits.push(id.clone());
            tx.commit()?;
            self.terminals.live.remove(&id);
            self.hook_files.remove(&id);
            self.opencode_before.remove(&id);
            if let Some(action) = self.retiring.remove(&id)
                && let Err(error) = self.finish_retiring(&id, action)
            {
                update.message = Some(format!("Could not close session history: {error:#}"));
            }
            update.data = Some(self.data()?);
        }
        let agents = self
            .terminals
            .live
            .iter()
            .filter_map(|(id, term)| {
                let (provider, _) = term.process.as_ref()?;
                Some((id.clone(), (provider.clone(), term.activity.clone())))
            })
            .collect();
        if self.observed != agents {
            self.observed = agents;
            update.agents = Some(self.observed.clone());
        }
        Ok(update)
    }

    fn opencode_baseline(
        &mut self,
        settings: &Preferences,
        session: &Session,
        resume: bool,
    ) -> Option<HashSet<String>> {
        if resume || session.preset != "opencode" {
            return None;
        }
        let name = agent::executable(settings, "opencode");
        let binary = agent::resolve(&name)?;
        match agent::opencode_ids(&binary, &session.cwd) {
            Ok(ids) => Some(ids),
            Err(error) => {
                self.provider_notes
                    .push(format!("OpenCode session discovery: {error:#}"));
                None
            }
        }
    }

    fn observe(&mut self, processes: Vec<agent::Process>) -> Result<bool> {
        let mut events = Vec::new();
        let mut failed = Vec::new();
        for (id, hooks) in &mut self.hook_files {
            if !self
                .terminals
                .live
                .get(id)
                .is_some_and(|term| term.process.is_some())
            {
                continue;
            }
            match hooks.read() {
                Ok(records) => {
                    events.extend(records.into_iter().map(|record| (id.clone(), record)))
                }
                Err(error) => {
                    self.provider_notes.push(format!("Agent hook: {error:#}"));
                    failed.push(id.clone());
                }
            }
        }
        for id in failed {
            self.hook_files.remove(&id);
        }
        if let Some(receiver) = &self.monitor {
            match receiver.try_recv() {
                Ok(Ok(records)) => {
                    self.monitor = None;
                    events.extend(records);
                }
                Ok(Err(error)) => {
                    self.monitor = None;
                    self.provider_notes
                        .push(format!("Agent metadata: {error:#}"));
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.monitor = None;
                    self.provider_notes
                        .push("Agent metadata worker disconnected".into());
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        if self.monitor.is_none() {
            let sessions = self.store.sessions()?;
            let mut codex = Vec::new();
            let mut opencode = Vec::new();
            for session in sessions {
                let Some((provider, pid)) = self
                    .terminals
                    .live
                    .get(&session.id)
                    .and_then(|term| term.process.as_ref())
                else {
                    continue;
                };
                match provider.as_str() {
                    "codex" => codex.push((session.id, *pid, session.cwd)),
                    "opencode" if session.native_id.is_none() => {
                        if let Some(baseline) = self.opencode_before.get(&session.id) {
                            opencode.push((session.id, session.cwd, baseline.clone()));
                        }
                    }
                    _ => {}
                }
            }
            // OpenCode's list is global. Require an unambiguous foreground writer before
            // attributing a newly created identifier to one of Orbit's panes.
            let open_processes = processes
                .iter()
                .filter(|process| {
                    Path::new(&process.name)
                        .file_name()
                        .is_some_and(|name| name == "opencode")
                        && i64::from(process.group) == process.foreground
                })
                .count();
            if open_processes != 1 {
                opencode.clear();
            }
            if !codex.is_empty() || !opencode.is_empty() {
                let settings = self.store.preferences()?;
                let (send, receive) = std::sync::mpsc::channel();
                std::thread::Builder::new()
                    .name("Orbit agent metadata".into())
                    .spawn(move || {
                        let output = (|| {
                            let mut events = agent::codex_events(&processes, codex)?;
                            if let Some(binary) =
                                agent::resolve(&agent::executable(&settings, "opencode"))
                            {
                                for (id, cwd, baseline) in opencode {
                                    let current = agent::opencode_ids(&binary, &cwd)?;
                                    let found: Vec<_> = current.difference(&baseline).collect();
                                    if let [conversation] = found.as_slice() {
                                        events.push((
                                            id,
                                            agent::hooks::Event {
                                                provider: "opencode".into(),
                                                cwd: Some(cwd),
                                                id: Some((*conversation).clone()),
                                                title: None,
                                                activity: None,
                                            },
                                        ));
                                    }
                                }
                            }
                            Ok(events)
                        })();
                        let _ = send.send(output);
                    })?;
                self.monitor = Some(receive);
            }
        }
        let mut changed = false;
        for (id, event) in events {
            let Some(term) = self.terminals.live.get_mut(&id) else {
                continue;
            };
            if term
                .process
                .as_ref()
                .is_none_or(|(provider, _)| provider != &event.provider)
            {
                continue;
            }
            let active_provider = term.process.as_ref().map(|(provider, _)| provider.clone());
            let session = self.store.session(&id)?;
            if let Some(cwd) = &event.cwd {
                let project = self.store.project(&session.project_id)?;
                let checkout = session.worktree.as_deref().unwrap_or(&project.path);
                if git::scoped_folder(checkout, cwd).is_err() {
                    continue;
                }
            }
            if let Some(activity) = event.activity
                && !term.activity_from_osc
            {
                term.activity = (activity != "idle").then_some(activity);
            }
            if active_provider.as_deref() == Some(event.provider.as_str())
                && let Some(title) = event.title
            {
                changed |= self.store.db.execute(
                    "UPDATE terminal_sessions SET title=?2,title_mode='prompt',updated_at=?3
                    WHERE id=?1 AND title_mode='default'",
                    rusqlite::params![id, title, now()],
                )? > 0;
            }
            if let Some(native) = event
                .id
                .filter(|value| agent::validate_id(&event.provider, value).is_ok())
                && session.native_id.is_none()
                && (session.preset == event.provider
                    || session.native_provider.as_deref() == Some(&event.provider))
            {
                changed |= self.store.db.execute(
                    "UPDATE terminal_sessions SET native_session_id=?2,resume_id=?2,
                    native_session_source='detected' WHERE id=?1 AND native_session_id IS NULL",
                    rusqlite::params![id, native],
                )? > 0;
                self.opencode_before.remove(&id);
            }
        }
        Ok(changed)
    }

    pub fn shutdown(mut self) -> Result<()> {
        self.shutting_down = true;
        let processes = agent::processes()?;
        let sessions: HashMap<_, _> = self
            .store
            .sessions()?
            .into_iter()
            .map(|session| (session.id.clone(), session))
            .collect();
        let ids: Vec<_> = self.terminals.live.keys().cloned().collect();
        let mut suspended = Vec::with_capacity(ids.len());
        for id in &ids {
            let Some(terminal) = self.terminals.live.get(id) else {
                continue;
            };
            let cwd = sessions
                .get(id)
                .and_then(|session| terminal_cwd(&self.store, session, terminal.pid));
            self.store.set_last_cwd(id, cwd.as_deref())?;
            let shell = sessions
                .get(id)
                .is_none_or(|session| !session_is_agent(session));
            suspended.push((id.clone(), shell));
        }
        for (id, shell) in suspended {
            if let Some(terminal) = self.terminals.live.get_mut(&id) {
                terminal.refresh_process(&processes);
                terminal.suspend(shell)?;
            }
        }
        let end = Instant::now() + Duration::from_millis(1200);
        while !self.terminals.live.is_empty() && Instant::now() < end {
            self.tick()?;
            std::thread::sleep(Duration::from_millis(12));
        }
        for (id, mut terminal) in self.terminals.live.drain() {
            let snapshot = terminal.screen.snapshot();
            self.store.suspend_session(&id, &snapshot, None)?;
        }
        self.store.shutdown()
    }
}

fn session_is_agent(session: &Session) -> bool {
    session.is_agent_session
        || agent::is_provider(&session.preset)
        || session.native_provider.is_some()
        || session.native_id.is_some()
}

fn terminal_cwd(store: &Store, session: &Session, pid: u32) -> Option<PathBuf> {
    let project = store.project(&session.project_id).ok()?;
    let checkout = git::checkout(&project, session.worktree.as_deref()).ok()?;
    let cwd = agent::directory(pid).ok().flatten()?;
    git::scoped_folder(&checkout, &cwd).ok()
}

fn merge_update(target: &mut Update, next: Update) {
    if next.data.is_some() {
        target.data = next.data;
    }
    if next.workspace.is_some() {
        target.workspace = next.workspace;
    }
    if next.git.is_some() {
        target.git = next.git;
    }
    target.frames.extend(next.frames);
    if next.agents.is_some() {
        target.agents = next.agents;
    }
    if next.detail.is_some() {
        target.detail = next.detail;
    }
    if next.selected_task.is_some() {
        target.selected_task = next.selected_task;
    }
    if next.diff.is_some() {
        target.diff = next.diff;
    }
    if next.focus.is_some() {
        target.focus = next.focus;
    }
    target.exits.extend(next.exits);
    target.cleared_history |= next.cleared_history;
    target.reset_scope |= next.reset_scope;
    if let Some(message) = next.message {
        target.message = Some(match target.message.take() {
            Some(existing) => format!("{existing} · {message}"),
            None => message,
        });
    }
}

fn task_prompt(task: &Task, detail: &TaskDetail, extra: Option<&str>) -> String {
    let mut prompt = format!(
        "Work on Orbit task {}: {}\n\n{}",
        task.id, task.title, task.description
    );
    if !detail.checks.is_empty() {
        prompt.push_str("\n\nAcceptance criteria:");
        for check in &detail.checks {
            prompt.push_str(&format!(
                "\n- [{}] {}",
                if check.done { "x" } else { " " },
                check.text
            ));
        }
    }
    if task.blocked && !task.block_reason.is_empty() {
        prompt.push_str(&format!("\n\nBlocker: {}", task.block_reason));
    }
    if !task.next_action.is_empty() {
        prompt.push_str(&format!("\n\nNext action: {}", task.next_action));
    }
    if let Some(extra) = extra {
        prompt.push_str(&format!("\n\n{extra}"));
    }
    prompt
}
