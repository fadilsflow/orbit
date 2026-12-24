mod new_session;
mod palette;
pub(super) use new_session::Draft as NewSessionDraft;
pub(super) use new_session::provider_missing as new_session_provider_missing;
pub(super) use palette::key as palette_key;
use std::fmt;

use design::{danger_button, divider_h, outline_button};
use rune::{FileDialogOptions, PopupMenu};
use rune_kit::{Callout, TextField};
use uuid::Uuid;

use super::*;
use crate::{
    agent,
    domain::{QuickCommand, Task, Workflow},
};

#[derive(Clone, Debug)]
pub(super) struct ConfirmLaunch {
    pub scope: Scope,
    pub options: Launch,
}

impl fmt::Display for ConfirmLaunch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Another Agent Session is running in this folder")
    }
}

impl std::error::Error for ConfirmLaunch {}

#[derive(Clone)]
pub(super) enum Form {
    Project,
    ProjectName(String),
    RemoveProject(String),
    Appearance(String),
    Palette,
    NewSession(NewSessionDraft),
    Custom,
    Worktree,
    RemoveWorktree(PathBuf),
    DiscardGitFile(String),
    Session(String),
    RenameSession(String),
    ArchiveSession(String),
    DeleteSession(String),
    Stop(String),
    CloseTab(Vec<String>),
    Restart(String, bool),
    Concurrent(ConfirmLaunch),
    Find(String),
    SearchTasks,
    RenameTab,
    Task(Box<Task>, Option<String>),
    DeleteTask(String),
    Check(String),
    Note(String),
    Link(String),
    StartTask(String),
    Workflow(Workflow),
    DeleteWorkflow(String),
    Preset(String),
    Shortcut(String),
    Typography,
    Quick(Option<QuickCommand>),
    ClearScrollback,
}

pub(super) struct Dialog {
    form: Form,
    fields: Vec<TextEdit>,
    selected: usize,
}

impl Dialog {
    pub(super) fn new(form: Form, values: &[&str]) -> Self {
        Self {
            form,
            selected: 0,
            fields: values.iter().map(|value| TextEdit::new(*value)).collect(),
        }
    }
}

pub(super) fn open_folder(_: &mut State, tx: &mut Tx) {
    tx.open_folder(
        FileDialogOptions {
            title: "Open an Orbit project".into(),
            ..FileDialogOptions::default()
        },
        |s: &mut State, result, _| match result {
            Ok(Some(path)) => add_project(s, path),
            Ok(None) => {}
            Err(error) => s.notice = Some(error.to_string()),
        },
    );
}

fn add_project(s: &mut State, path: PathBuf) {
    s.dialog = None;
    s.request(move |core| {
        let project = core.store.add_project(&path)?;
        core.select(Scope {
            project,
            worktree: None,
        })
    });
}

fn title(form: &Form) -> &str {
    match form {
        Form::Project => "Open a project",
        Form::ProjectName(_) => "Rename project",
        Form::RemoveProject(_) => "Remove project?",
        Form::Appearance(_) => "Project appearance",
        Form::Palette => "Command palette",
        Form::NewSession(_) => "New session",
        Form::Custom => "Run a command",
        Form::Worktree => "Create worktree",
        Form::RemoveWorktree(_) => "Remove worktree",
        Form::DiscardGitFile(_) => "Discard file changes?",
        Form::Session(_) => "Session details",
        Form::RenameSession(_) => "Rename session",
        Form::ArchiveSession(_) => "Archive session?",
        Form::DeleteSession(_) => "Permanently delete session?",
        Form::Stop(_) => "Stop session?",
        Form::CloseTab(_) => "Close tab and stop running terminals?",
        Form::Restart(_, true) => "Resume exact conversation",
        Form::Restart(_, false) => "Restart session?",
        Form::Concurrent(_) => "Run agents in the same folder?",
        Form::Find(_) => "Find in terminal",
        Form::SearchTasks => "Search tasks",
        Form::RenameTab => "Rename tab",
        Form::Task(task, _) if task.id.is_empty() => "New task",
        Form::Task(..) => "Edit task",
        Form::DeleteTask(_) => "Delete task?",
        Form::Check(_) => "Add acceptance criterion",
        Form::Note(_) => "Add note",
        Form::Link(_) => "Link to task",
        Form::StartTask(_) => "Start task session",
        Form::Workflow(_) => "Workflow state",
        Form::DeleteWorkflow(_) => "Delete workflow state?",
        Form::Preset(_) => "Configure executable",
        Form::Shortcut(_) => "Edit shortcut",
        Form::Typography => "Terminal typography",
        Form::Quick(_) => "Quick command",
        Form::ClearScrollback => "Clear exited scrollback?",
    }
}

pub(super) fn new_session(s: &State, project: Option<String>) -> Dialog {
    Dialog::new(
        Form::NewSession(NewSessionDraft {
            project: project.or_else(|| new_session::default_project(s)),
            preset: new_session::default_preset(s),
        }),
        &[""],
    )
}

pub(super) fn new_session_draft(s: &State) -> Option<&NewSessionDraft> {
    match s.dialog.as_ref()?.form {
        Form::NewSession(ref draft) => Some(draft),
        _ => None,
    }
}

pub(super) fn new_session_select_width() -> f32 {
    new_session::SELECT_WIDTH
}

pub(super) fn set_new_session_project(s: &mut State, project: String) {
    if let Some(Dialog {
        form: Form::NewSession(draft),
        ..
    }) = s.dialog.as_mut()
    {
        draft.project = Some(project);
    }
}

pub(super) fn set_new_session_preset(s: &mut State, preset: String) {
    if let Some(Dialog {
        form: Form::NewSession(draft),
        ..
    }) = s.dialog.as_mut()
    {
        draft.preset = preset;
    }
}

pub(super) fn render(s: &State, d: &Dialog, p: &Palette, k: &Kit) -> El {
    if let Form::NewSession(draft) = &d.form {
        let panel = col()
            .key("dialog")
            .role("dialog")
            .label("New session")
            .w(new_session::DIALOG_WIDTH)
            .max_w_frac(0.94)
            .max_h_frac(0.9)
            .padding(18.0)
            .radius(12.0)
            .fill(p.elevated)
            .border(1.0, p.rule)
            .modal(false, |s: &mut State| {
                s.launch_menu = None;
                s.dialog = None;
            })
            .child(new_session::view(s, d, draft, p, k));
        return col()
            .key("dialog-backdrop")
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .center()
            .fill(k.c.scrim)
            .child(panel);
    }
    let mut body = col().gap(10.0).w_full();
    let mut labels: Vec<(&str, bool)> = match &d.form {
        Form::Project => vec![("Absolute folder path", false)],
        Form::ProjectName(_) => vec![("Project name", false)],
        Form::Appearance(_) => vec![
            ("Kind (icon, emoji, letters or github)", false),
            ("Value", false),
        ],
        Form::Palette => Vec::new(),
        Form::Custom => vec![("Command", true)],
        Form::Worktree => vec![("Worktree name", false), ("Base branch or commit", false)],
        Form::RemoveWorktree(_) => vec![("Type discard to include uncommitted changes", false)],
        Form::DiscardGitFile(_) => vec![("Type discard to confirm", false)],
        Form::Session(_) => vec![
            ("Name", false),
            ("Notes", true),
            ("Next action", false),
            ("Native conversation ID", false),
        ],
        Form::RenameSession(_) => vec![("Session name", false)],
        Form::Restart(_, true) => vec![
            (
                "Native conversation ID (leave blank to use saved ID)",
                false,
            ),
            (
                "Type concurrent to allow another agent in this folder",
                false,
            ),
        ],
        Form::Restart(_, false) => vec![(
            "Type concurrent to allow another agent in this folder",
            false,
        )],
        Form::Find(_) => vec![("Search terminal output", false)],
        Form::SearchTasks => vec![("Title or task ID", false)],
        Form::RenameTab => vec![("Tab name", false)],
        Form::Task(..) => vec![
            ("Title", false),
            ("Description (Markdown)", true),
            ("Workflow state", false),
            ("Priority", false),
            ("Assignee", false),
            ("Label", false),
            ("Due date", false),
            ("Blocker", false),
            ("Next action", false),
        ],
        Form::Check(_) => vec![("Acceptance criterion", false)],
        Form::Note(_) => vec![("Note", true)],
        Form::Link(_) => vec![("Task ID", false)],
        Form::StartTask(_) => vec![
            ("Provider (codex, claude, antigravity, opencode)", false),
            ("Additional context", true),
        ],
        Form::Workflow(_) => vec![
            ("Name", false),
            ("Color", false),
            ("Symbol", false),
            ("Closed (yes or no)", false),
        ],
        Form::Preset(_) => vec![("Executable", false), ("Arguments, one per line", true)],
        Form::Shortcut(_) => vec![("Chord", false)],
        Form::Typography => vec![
            ("Font family", false),
            ("Font size", false),
            ("Line height", false),
            ("Scrollback lines", false),
        ],
        Form::Quick(_) => vec![("Name", false), ("Command", true)],
        _ => Vec::new(),
    };
    labels.truncate(d.fields.len());
    for (index, (name, multi)) in labels.into_iter().enumerate() {
        let mut input = TextField::new(name, &d.fields[index])
            .on_edit(move |s: &mut State| &mut s.dialog.as_mut().unwrap().fields[index])
            .on_submit(|s: &mut State, _| {
                if !s
                    .dialog
                    .as_ref()
                    .is_some_and(|d| matches!(d.form, Form::Palette))
                {
                    submit(s);
                }
            });
        if multi {
            input = input.multiline();
        }
        body = body.child(input.build(k).key(format!("dialog-field-{index}")));
    }
    match &d.form {
        Form::Palette => body = body.child(palette::view(s, d, p, k)),
        Form::Project => body = body.child(outline_button(k, "Browse…", open_folder)),
        Form::RemoveProject(_) => {
            body = body.child(
                Callout::warning()
                    .description("Orbit will stop the project's terminals and remove its local records. The folder and Git worktrees stay on disk.")
                    .build(k),
            )
        }
        Form::Stop(_) => {
            body = body.child(
                Callout::warning()
                    .description("The process and its children will be stopped. You can reopen the session from history.")
                    .build(k),
            )
        }
        Form::CloseTab(_) => {
            body = body.child(
                Callout::warning()
                    .description("Orbit will close every pane in this tab and stop its running terminals. The sessions stay in history.")
                    .build(k),
            )
        }
        Form::ArchiveSession(_) => {
            body = body.child(
                Callout::warning()
                    .description("Orbit will stop the terminal and move the session to Archived. You can restore its history later.")
                    .build(k),
            )
        }
        Form::DeleteSession(id) => {
            let name = s.data.sessions.iter().find(|item| &item.id == id)
                .map_or("this session", |item| item.title.as_str());
            body = body.child(
                Callout::danger()
                    .description(format!("Orbit will close “{name}” and permanently remove its local history and task link. The provider’s conversation files stay on disk."))
                    .build(k),
            )
        }
        Form::RemoveWorktree(path) => {
            body = body.child(
                Callout::warning()
                    .description(path.display().to_string())
                    .build(k),
            )
        }
        Form::DiscardGitFile(path) => {
            body = body.child(
                Callout::danger()
                    .description(format!(
                        "Discard unstaged changes in {path}. Untracked files will be deleted."
                    ))
                    .build(k),
            )
        }
        Form::Concurrent(_) => {
            body = body.child(
                Callout::warning()
                    .description("The agents will share the same checkout and can write the same files.")
                    .build(k),
            )
        }
        Form::ClearScrollback => {
            body = body.child(
                Callout::warning()
                    .description("Orbit will delete stored output for exited sessions.")
                    .build(k),
            )
        }
        Form::DeleteTask(_) => {
            body = body.child(
                Callout::danger()
                    .description("The task, checklist, and notes will be deleted. Linked sessions will be kept.")
                    .build(k),
            )
        }
        Form::DeleteWorkflow(_) => {
            body = body.child(
                Callout::warning()
                    .description("Tasks in this state move to the first remaining state.")
                    .build(k),
            )
        }
        Form::Task(..) => {
            body = body.child(
                label(
                    format!(
                        "States: {}",
                        s.data
                            .workflows
                            .iter()
                            .map(|state| state.name.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                    12.0,
                    440.0,
                    p.quiet,
                )
                .wrap(),
            )
        }
        _ => {}
    }
    let is_palette = matches!(d.form, Form::Palette);
    let destructive = matches!(
        d.form,
        Form::RemoveProject(_)
            | Form::Stop(_)
            | Form::CloseTab(_)
            | Form::DeleteSession(_)
            | Form::DeleteTask(_)
            | Form::DeleteWorkflow(_)
            | Form::RemoveWorktree(_)
            | Form::DiscardGitFile(_)
            | Form::ClearScrollback
    );
    let width = if matches!(d.form, Form::Task(..)) {
        640.0
    } else if is_palette {
        540.0
    } else {
        480.0
    };
    let confirm = match &d.form {
        Form::Find(_) => "Find",
        Form::SearchTasks => "Search",
        Form::Project => "Open",
        Form::Stop(_) => "Stop",
        Form::CloseTab(_) => "Stop and close",
        Form::ArchiveSession(_) => "Archive",
        Form::Restart(_, true) => "Resume",
        Form::Restart(_, false) => "Restart",
        Form::Concurrent(_) | Form::Custom | Form::StartTask(_) => "Run",
        Form::DeleteTask(_) | Form::DeleteWorkflow(_) | Form::DeleteSession(_) => "Delete",
        Form::RemoveWorktree(_) | Form::RemoveProject(_) => "Remove",
        Form::DiscardGitFile(_) => "Discard",
        Form::ClearScrollback => "Clear",
        _ => "Save",
    };
    let mut panel = col()
        .key("dialog")
        .role("dialog")
        .label(title(&d.form))
        .w(width)
        .max_w_frac(0.94)
        .max_h_frac(0.9)
        .padding(if is_palette { 14.0 } else { 18.0 })
        .gap(if is_palette { 10.0 } else { 14.0 })
        .radius(12.0)
        .fill(p.elevated)
        .border(1.0, p.rule)
        .modal(false, |s: &mut State| s.dialog = None);
    if !is_palette {
        panel = panel
            .child(label(title(&d.form), 17.0, 650.0, p.ink))
            .child(divider_h(k));
    }
    panel = panel.child(
        col()
            .min_h(0.0)
            .max_h(530.0)
            .w_full()
            .scroll(rune::ScrollSpec::default())
            .child(body),
    );
    if !is_palette {
        let confirm_el = if destructive {
            danger_button(k, confirm, |s, _| submit(s))
        } else {
            primary(k, confirm, |s, _| submit(s))
        }
        .key("dialog-confirm");
        let actions = row()
            .w_full()
            .gap(8.0)
            .justify_end()
            .center_y()
            .child(outline_button(k, "Cancel", |s, _| s.dialog = None).key("dialog-cancel"))
            .child(confirm_el);
        panel = panel.child(divider_h(k)).child(actions);
    }
    col()
        .key("dialog-backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(k.c.scrim)
        .child(panel)
}

fn submit(s: &mut State) {
    let Some(dialog) = s.dialog.take() else {
        return;
    };
    let value = |index: usize| {
        dialog
            .fields
            .get(index)
            .map(|field| field.text.to_owned())
            .unwrap_or_default()
    };
    match &dialog.form {
        Form::Project => add_project(s, PathBuf::from(value(0).trim())),
        Form::RemoveProject(id) => {
            let id = id.clone();
            s.request(move |core| core.delete_project(&id));
        }
        Form::ProjectName(id) => {
            let (id, name) = (id.clone(), value(0));
            s.change(move |core| core.store.rename_project(&id, &name));
        }
        Form::Appearance(id) => {
            let (id, kind, appearance) = (id.clone(), value(0), value(1));
            s.change(move |core| core.store.set_appearance(&id, &kind, &appearance));
        }
        Form::Palette => s.dialog = Some(dialog),
        Form::NewSession(draft) => new_session::submit(s, draft, value(0)),
        Form::Custom => s.launch(Launch {
            preset: "custom".into(),
            custom: Some(value(0)),
            ..Launch::default()
        }),
        Form::Worktree => {
            if let Some(scope) = s.scope.clone() {
                let (name, base) = (value(0), value(1));
                s.request(move |core| {
                    let project = core.store.project(&scope.project)?;
                    let path =
                        git::create_worktree(&project, &core.store.root, name.trim(), &base)?;
                    core.select(Scope {
                        project: scope.project,
                        worktree: Some(path),
                    })
                });
            }
        }
        Form::RemoveWorktree(path) => {
            if let Some(scope) = s.scope.clone() {
                let path = path.clone();
                let force = value(0).trim() == "discard";
                s.request(move |core| {
                    anyhow::ensure!(
                        !core
                            .store
                            .sessions()?
                            .iter()
                            .any(|session| session.worktree.as_ref() == Some(&path)
                                && core.terminals.live.contains_key(&session.id)),
                        "Stop the worktree's sessions before removing it"
                    );
                    let project = core.store.project(&scope.project)?;
                    git::remove_worktree(&project, &path, force)?;
                    core.select(Scope {
                        project: scope.project,
                        worktree: None,
                    })
                });
            }
        }
        Form::DiscardGitFile(path) => {
            if value(0).trim() != "discard" {
                s.notice = Some("Type discard to confirm".into());
                return;
            }
            if let Some(scope) = s.scope.clone() {
                let path = path.clone();
                s.request_git(move |core| {
                    let project = core.store.project(&scope.project)?;
                    git::discard(&project, scope.worktree.as_deref(), &path)?;
                    core.git(scope)
                });
            }
        }
        Form::Session(id) => {
            let (id, name, notes, next, native) =
                (id.clone(), value(0), value(1), value(2), value(3));
            s.change(move |core| {
                let session = core.store.session(&id)?;
                if !native.trim().is_empty() && session.native_id.as_deref() != Some(native.trim())
                {
                    agent::validate_id(
                        session
                            .native_provider
                            .as_deref()
                            .unwrap_or(&session.preset),
                        native.trim(),
                    )?;
                }
                core.store.session_notes(&id, &name, &notes, &next, &native)
            });
        }
        Form::RenameSession(id) => {
            let (id, title) = (id.clone(), value(0));
            s.change(move |core| core.store.rename_session(&id, &title));
        }
        Form::ArchiveSession(id) | Form::DeleteSession(id) => {
            let action = if matches!(dialog.form, Form::ArchiveSession(_)) {
                crate::workspace::RetireSession::Archive
            } else {
                crate::workspace::RetireSession::Delete
            };
            let id = id.clone();
            s.request(move |core| core.retire_session(&id, action));
        }
        Form::Stop(id) => {
            let id = id.clone();
            s.request(move |core| core.stop(&id));
        }
        Form::CloseTab(sessions) => {
            let sessions = sessions.clone();
            s.close_tab_sessions(&sessions);
            s.request(move |core| {
                for id in &sessions {
                    core.stop(id)?;
                }
                Ok(Update::default())
            });
        }
        Form::Restart(id, resume) => {
            let id = id.clone();
            let resume = *resume;
            let native = if resume { value(0) } else { String::new() };
            let allow = value(usize::from(resume)) == "concurrent";
            s.request(move |core| {
                if !native.trim().is_empty() {
                    let session = core.store.session(&id)?;
                    agent::validate_id(
                        session
                            .native_provider
                            .as_deref()
                            .unwrap_or(&session.preset),
                        native.trim(),
                    )?;
                    core.store.session_notes(
                        &id,
                        &session.title,
                        &session.notes,
                        &session.next_action,
                        &native,
                    )?;
                }
                core.restart(&id, resume, allow)
            });
        }
        Form::Concurrent(retry) => {
            let (scope, options) = (retry.scope.clone(), retry.options.clone());
            s.request(move |core| core.start(scope, options));
        }
        Form::Find(id) => {
            let (id, text) = (id.clone(), value(0));
            s.request(move |core| core.search(&id, &text));
        }
        Form::SearchTasks => {
            s.task_search = TextEdit::new(value(0));
            s.current_task = None;
        }
        Form::RenameTab => {
            s.layout.rename(&value(0));
            s.save_layout();
        }
        Form::Task(task, linked) => {
            let mut task = task.as_ref().clone();
            let linked = linked.clone();
            task.title = value(0);
            task.description = value(1);
            task.status = value(2);
            task.priority = value(3);
            task.assignee = value(4);
            task.label = value(5);
            task.due_date = value(6);
            task.block_reason = value(7);
            task.blocked = !task.block_reason.trim().is_empty();
            task.next_action = value(8);
            s.request(move |core| {
                let id = core
                    .store
                    .save_task_with_session(&task, linked.as_deref())?;
                Ok(Update {
                    detail: Some((id.clone(), core.store.task_detail(&id)?)),
                    selected_task: Some(id),
                    data: Some(core.data()?),
                    ..Update::default()
                })
            });
        }
        Form::DeleteTask(id) => {
            let id = id.clone();
            s.current_task = None;
            s.change(move |core| core.store.delete_task(&id));
        }
        Form::Check(id) | Form::Note(id) => {
            let (id, text, note) = (id.clone(), value(0), matches!(&dialog.form, Form::Note(_)));
            s.request(move |core| {
                if note {
                    core.store.add_note(&id, &text)?;
                } else {
                    core.store.add_check(&id, &text)?;
                }
                Ok(Update {
                    detail: Some((id.clone(), core.store.task_detail(&id)?)),
                    ..Update::default()
                })
            });
        }
        Form::Link(session) => {
            let (session, task) = (session.clone(), value(0));
            s.change(move |core| core.store.link_session(&session, Some(task.trim())));
        }
        Form::StartTask(id) => {
            let (preset, prompt, task) = (value(0).trim().to_owned(), value(1), id.clone());
            s.launch(Launch {
                preset,
                prompt: Some(prompt),
                task: Some(task),
                ..Launch::default()
            });
        }
        Form::Workflow(state) => {
            let mut state = state.clone();
            state.name = value(0);
            state.color = value(1);
            state.symbol = value(2);
            state.closed = value(3).trim().eq_ignore_ascii_case("yes");
            s.change(move |core| core.store.save_workflow(&state));
        }
        Form::DeleteWorkflow(id) => {
            let id = id.clone();
            s.change(move |core| core.store.delete_workflow(&id));
        }
        Form::Preset(id) => {
            let (id, executable, args) = (id.clone(), value(0), value(1));
            s.preferences(move |settings| {
                let entry = settings.presets.entry(id).or_default();
                entry.executable = executable.trim().into();
                entry.args = args.lines().map(str::to_owned).collect();
            });
        }
        Form::Shortcut(id) => {
            let (id, chord) = (id.clone(), value(0).trim().to_owned());
            s.change(move |core| {
                let mut settings = core.store.preferences()?;
                anyhow::ensure!(
                    chord.is_empty()
                        || !settings
                            .shortcuts
                            .iter()
                            .any(|(action, value)| action != &id && value == &chord),
                    "That shortcut is already assigned"
                );
                settings.shortcuts.insert(id, chord);
                core.store.save_preferences(&settings)
            });
        }
        Form::Typography => {
            let (family, size, spacing, lines) = (value(0), value(1), value(2), value(3));
            s.change(move |core| {
                let mut settings = core.store.preferences()?;
                settings.font_family = family.trim().into();
                settings.font_size = size.parse::<f32>()?.clamp(9.0, 32.0);
                settings.line_height = spacing.parse::<f32>()?.clamp(1.0, 2.3);
                settings.scrollback = lines.parse::<usize>()?.clamp(100, 20000);
                anyhow::ensure!(
                    settings.font_size.is_finite() && settings.line_height.is_finite(),
                    "Use a finite font size and line height"
                );
                core.store.save_preferences(&settings)
            });
        }
        Form::Quick(command) => {
            let (id, project) = command
                .as_ref()
                .map(|command| (command.id.clone(), command.project_id.clone()))
                .unwrap_or_else(|| (Uuid::new_v4().to_string(), None));
            let (label, command) = (value(0), value(1));
            s.change(move |core| {
                core.store
                    .save_command(&id, project.as_deref(), &label, &command)
            });
        }
        Form::ClearScrollback => s.request(|core| {
            core.store.clear_exited_snapshots()?;
            core.terminals.history.clear();
            Ok(Update {
                cleared_history: true,
                ..Update::default()
            })
        }),
    }
}

pub(super) fn edit_task(s: &mut State, task: Task, linked: Option<String>) {
    let fields = [
        task.title.clone(),
        task.description.clone(),
        task.status.clone(),
        task.priority.clone(),
        task.assignee.clone(),
        task.label.clone(),
        task.due_date.clone(),
        task.block_reason.clone(),
        task.next_action.clone(),
    ];
    let values: Vec<_> = fields.iter().map(String::as_str).collect();
    s.dialog = Some(Dialog::new(Form::Task(Box::new(task), linked), &values));
}

pub(super) fn edit_workflow(s: &mut State, state: Workflow) {
    let (name, color, symbol, closed) = (
        state.name.clone(),
        state.color.clone(),
        state.symbol.clone(),
        state.closed,
    );
    s.dialog = Some(Dialog::new(
        Form::Workflow(state),
        &[&name, &color, &symbol, if closed { "yes" } else { "no" }],
    ));
}

pub(super) fn picker(
    s: &mut State,
    tx: &mut Tx,
    anchor: &str,
    current: &str,
    entries: Vec<(String, String)>,
    select: impl FnOnce(&mut State, String, &mut Tx) + 'static,
) {
    let _ = s;
    tx.popup_menu(
        PopupMenu::picker(entries, current),
        anchor,
        move |s: &mut State, picked, tx| {
            if let Some(value) = picked {
                select(s, value.into(), tx);
            }
        },
    );
}
