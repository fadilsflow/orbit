use super::sidebar::session_row;
use super::*;
use crate::domain::{Session, Task, Workflow};
use anomaly_rune_ui::{
    Button, ButtonSize, ButtonTone, Callout, EmptyState, Segmented, StatusPill, Tone,
};
use design::{divider_h, icon_button, icons, outline_button, search_field, small_action};
use rune_kit::{Checkbox, Collapsible, Markdown};
use uuid::Uuid;

#[derive(Clone)]
struct TaskDrag(String);

pub(in crate::ui) fn tasks(s: &State, p: Paint, compact: bool) -> El {
    let scope = s.scope.as_ref();
    let project = scope.and_then(|scope| {
        s.data
            .projects
            .iter()
            .find(|project| project.id == scope.project)
    });
    let has_filter = !s.task_filter.is_empty() || !s.task_priority.is_empty();
    let mut bar = row()
        .key("tasks-toolbar")
        .h(p.m.row_h)
        .gap(if compact { 4.0 } else { p.m.label_gap })
        .w_full()
        .center_y()
        .px(if compact { 8.0 } else { p.m.row_px })
        .fill(p.k.c.bg_base)
        .border_sides([0.0, 0.0, 1.0, 0.0], p.k.c.border_muted)
        .child(if compact {
            design::icon_control(&icons::FOLDER, "Choose project")
                .side(24.0)
                .pressed(project.is_some())
                .help(project.map_or("Choose project", |project| project.name.as_str()))
                .on_press(choose_project)
                .build(p.k)
                .key("task-project")
        } else {
            Button::new(project.map_or("Choose project", |project| project.name.as_str()))
                .icon(&icons::FOLDER)
                .tone(ButtonTone::Neutral)
                .size(ButtonSize::Regular)
                .on_press(choose_project)
                .build(p)
                .key("task-project")
        })
        .child(el().grow(1.0))
        // Keep filter and search grouped immediately left of List/Board per DESIGN_SYSTEM.md.
        .child(
            design::icon_control(&icons::SLIDERS, "Filter tasks")
                .pressed(has_filter)
                .on_press(task_filters)
                .build(p.k)
                .key("task-filters"),
        )
        .child(if compact {
            icon_button(p, &icons::MAGNIFYING_GLASS, "Search tasks", |s, _| {
                s.dialog = Some(Dialog::new(
                    Form::SearchTasks,
                    &[s.task_search.text.as_str()],
                ))
            })
        } else {
            search_field(p, "Search tasks", &s.task_search, |s| &mut s.task_search)
                .w(220.0)
                .shrink()
        })
        .child(
            Segmented::new(
                "task-layout",
                &["List", "Board"],
                Some(usize::from(s.task_board)),
            )
            .label("Task layout")
            .on_pick(|s: &mut State, index, _| s.task_board = index == 1)
            .build(p),
        )
        .child(
            icon_button(
                p,
                &icons::SETTINGS_GEAR,
                "Manage task states",
                workflow_menu,
            )
            .key("workflow-menu"),
        );
    if let Some(project) = project {
        let id = project.id.clone();
        bar = bar.child(if compact {
            design::icon_control(&icons::PLUS, "New task")
                .side(24.0)
                .variant(rune_kit::IconButtonVariant::Submit)
                .on_press(move |s: &mut State, _: &mut Tx| new_task(s, &id))
                .build(p.k)
                .key("new-task")
        } else {
            Button::new("New task")
                .icon(&icons::PLUS)
                .tone(ButtonTone::Primary)
                .size(ButtonSize::Regular)
                .on_press(move |s: &mut State| new_task(s, &id))
                .build(p)
                .key("new-task")
        });
    }
    let query = s.task_search.text.trim().to_lowercase();
    let matching: Vec<_> = s
        .data
        .tasks
        .iter()
        .filter(|task| {
            scope.is_some_and(|scope| task.project_id == scope.project)
                && (s.task_filter.is_empty() || task.status == s.task_filter)
                && (s.task_priority.is_empty() || task.priority == s.task_priority)
                && (query.is_empty()
                    || [
                        &task.id,
                        &task.title,
                        &task.description,
                        &task.label,
                        &task.assignee,
                    ]
                    .iter()
                    .any(|value| value.to_lowercase().contains(&query)))
        })
        .collect();
    let items = if s.task_board {
        let mut board = row().gap(12.0).padding(16.0).h_full();
        for workflow in s
            .data
            .workflows
            .iter()
            .filter(|state| s.task_filter.is_empty() || state.name == s.task_filter)
        {
            let mut cards = col().gap(10.0).min_h(0.0).w(244.0);
            for task in matching.iter().filter(|task| task.status == workflow.name) {
                cards = cards.child(task_card(
                    task,
                    p,
                    true,
                    s.current_task.as_ref() == Some(&task.id),
                ));
            }
            let drop_state = workflow.name.clone();
            board = board.child(
                col()
                    .on_payload_drop_as(move |s: &mut State, source: &TaskDrag, _, _| {
                        let (id, status) = (source.0.clone(), drop_state.clone());
                        s.change(move |core| {
                            let mut task = core.store.task(&id)?;
                            task.status = status;
                            core.store.save_task(&task)?;
                            Ok(())
                        });
                    })
                    .w(268.0)
                    .h_full()
                    .gap(12.0)
                    .padding(12.0)
                    .radius(p.m.radii.xl)
                    .fill(p.k.c.layer_01)
                    .border(1.0, p.k.c.border_muted)
                    .child(workflow_heading(workflow, p))
                    .child(scroll("board-items", cards)),
            );
        }
        row()
            .grow(1.0)
            .min_h(0.0)
            .min_w(0.0)
            .scroll_x()
            .child(board)
    } else {
        let mut list = col().w_full().px(p.m.row_px).py(14.0).gap(4.0);
        for workflow in &s.data.workflows {
            let group: Vec<_> = matching
                .iter()
                .filter(|task| task.status == workflow.name)
                .collect();
            if group.is_empty() {
                continue;
            }
            list = list.child(workflow_heading(workflow, p).pt(16.0).pb(8.0));
            for task in group {
                list = list.child(task_card(
                    task,
                    p,
                    false,
                    s.current_task.as_ref() == Some(&task.id),
                ));
            }
        }
        if matching.is_empty() {
            list = list.child(
                EmptyState::new(
                    "tasks-empty",
                    &icons::CHECKLIST,
                    if project.is_some() {
                        "No matching tasks"
                    } else {
                        "Select a project to view its tasks"
                    },
                )
                .description("Create a task or adjust your filters and search.")
                .build(p),
            );
        }
        scroll("task-list", list)
    };
    let mut body = row()
        .w_full()
        .min_h(0.0)
        .grow(1.0)
        .child(col().grow(1.0).min_w(0.0).h_full().child(items));
    if let Some(task) = s
        .current_task
        .as_ref()
        .and_then(|id| s.data.tasks.iter().find(|task| &task.id == id))
    {
        body = if compact {
            row()
                .grow(1.0)
                .min_h(0.0)
                .w_full()
                .child(task_detail(s, task, p).w_full().max_w_frac(1.0))
        } else {
            body.child(task_detail(s, task, p))
        };
    }
    col()
        .grow(1.0)
        .min_h(0.0)
        .min_w(0.0)
        .w_full()
        .child(bar)
        .child(body)
}

fn choose_project(s: &mut State, tx: &mut Tx) {
    let choices = s
        .data
        .projects
        .iter()
        .filter(|project| !project.archived)
        .map(|project| (project.id.clone(), project.name.clone()))
        .collect();
    let current = s
        .scope
        .as_ref()
        .map(|scope| scope.project.clone())
        .unwrap_or_default();
    dialogs::picker(s, tx, "task-project", &current, choices, |s, id, _| {
        s.select(Scope {
            project: id,
            worktree: None,
        })
    });
}

fn task_filters(s: &mut State, tx: &mut Tx) {
    let mut entries = vec![(String::new(), "Clear filters".into())];
    entries.extend(
        s.data
            .workflows
            .iter()
            .map(|state| (format!("state:{}", state.name), state.name.clone())),
    );
    entries.extend(
        ["Urgent", "High", "Medium", "Low"]
            .map(|value| (format!("priority:{value}"), format!("{value} priority"))),
    );
    dialogs::picker(s, tx, "task-filters", "", entries, |s, value, _| {
        if let Some(state) = value.strip_prefix("state:") {
            s.task_filter = state.into();
        } else if let Some(priority) = value.strip_prefix("priority:") {
            s.task_priority = priority.into();
        } else {
            s.task_filter.clear();
            s.task_priority.clear();
        }
    });
}

fn workflow_menu(s: &mut State, tx: &mut Tx) {
    let mut options = vec![("add".into(), "Add workflow state…".into())];
    options.extend(s.data.workflows.iter().flat_map(|state| {
        [
            (format!("edit:{}", state.id), format!("Edit {}", state.name)),
            (
                format!("up:{}", state.id),
                format!("Move {} up", state.name),
            ),
            (
                format!("down:{}", state.id),
                format!("Move {} down", state.name),
            ),
            (
                format!("delete:{}", state.id),
                format!("Delete {}", state.name),
            ),
        ]
    }));
    dialogs::picker(s, tx, "workflow-menu", "", options, |s, action, _| {
        if action == "add" {
            dialogs::edit_workflow(
                s,
                Workflow {
                    id: format!("state-{}", Uuid::new_v4()),
                    name: String::new(),
                    color: "#9d9d9d".into(),
                    symbol: "○".into(),
                    closed: false,
                },
            );
        } else if let Some((verb, id)) = action.split_once(':') {
            let id = id.to_owned();
            match verb {
                "edit" => {
                    if let Some(state) = s
                        .data
                        .workflows
                        .iter()
                        .find(|state| state.id == id)
                        .cloned()
                    {
                        dialogs::edit_workflow(s, state);
                    }
                }
                "up" | "down" => {
                    let offset = if verb == "up" { -1 } else { 1 };
                    s.change(move |core| core.store.move_workflow(&id, offset));
                }
                "delete" => s.dialog = Some(Dialog::new(Form::DeleteWorkflow(id), &[])),
                _ => {}
            }
        }
    });
}

fn workflow_color(workflow: &Workflow, p: Paint) -> Color {
    workflow
        .color
        .strip_prefix('#')
        .filter(|value| value.len() == 6)
        .and_then(|value| u32::from_str_radix(value, 16).ok())
        .map_or(p.accent(), Color::srgb)
}

fn workflow_heading(workflow: &Workflow, p: Paint) -> El {
    let ink = workflow_color(workflow, p);
    row()
        .center_y()
        .gap(7.0)
        .px(4.0)
        .child(label(&workflow.symbol, 14.0, 600.0, ink).a11y_hidden())
        .child(label(&workflow.name, 13.0, 650.0, p.text()).truncate())
}

fn priority_color(priority: &str, p: Paint) -> Color {
    match priority {
        "Urgent" => p.danger(),
        "High" => p.warning(),
        "Medium" => p.muted(),
        _ => p.faint(),
    }
}

fn task_card(task: &Task, p: Paint, board: bool, selected: bool) -> El {
    let id = task.id.clone();
    let mut action = if board {
        col().gap(8.0).padding(14.0).border(
            1.0,
            if selected {
                p.accent().alpha(0.65)
            } else {
                p.k.c.border_muted
            },
        )
    } else {
        row()
            .gap(10.0)
            .px(12.0)
            .h(p.m.row_h)
            .center_y()
            .border_sides([0.0, 0.0, 1.0, 0.0], p.k.c.border_weak)
    };
    if board {
        action = action.drag_payload(TaskDrag(id.clone()));
    }
    action = action
        .key(format!("task-{id}"))
        .w_full()
        .radius(if board { p.m.radii.lg } else { p.m.radii.md })
        .role("button")
        .focusable(true)
        .hover_fill(if selected {
            p.k.c.layer_03
        } else {
            p.k.c.hover
        })
        .fill(if selected {
            p.k.c.layer_03
        } else if board {
            p.k.c.layer_01
        } else {
            Color::TRANSPARENT
        })
        .on_press(move |s: &mut State, _: &mut Tx| select_task(s, id.clone()));

    let id_text = label(&task.id, 12.0, 500.0, p.faint())
        .font(rune::TextStyle::new(12.0, 500.0).mono())
        .shrink();
    let title = label(&task.title, 14.0, 560.0, p.text());
    if board {
        let mut meta = row().center_y().gap(6.0).w_full();
        if task.blocked {
            meta = meta.child(
                StatusPill::new("Blocked")
                    .tone(Tone::Danger)
                    .dot(true)
                    .build(p),
            );
        } else {
            meta = meta.child(label(
                &task.priority,
                12.0,
                520.0,
                priority_color(&task.priority, p),
            ));
        }
        if !task.label.is_empty() {
            meta = meta.child(design::pill(p, &task.label, Tone::Neutral));
        }
        action.child(id_text).child(title.wrap()).child(meta)
    } else {
        action = action
            .child(id_text.w(58.0))
            .child(title.grow(1.0).truncate());
        if !task.label.is_empty() {
            action = action.child(design::pill(p, &task.label, Tone::Neutral));
        }
        if task.blocked {
            action = action.child(
                StatusPill::new("Blocked")
                    .tone(Tone::Danger)
                    .dot(true)
                    .build(p),
            );
        } else {
            action = action.child(
                label(
                    &task.priority,
                    12.0,
                    500.0,
                    priority_color(&task.priority, p),
                )
                .w(58.0),
            );
        }
        if task.assignee != "Unassigned" {
            action = action.child(
                label(&task.assignee, 12.0, 480.0, p.muted())
                    .max_w(110.0)
                    .truncate(),
            );
        }
        action
    }
}

pub(super) fn select_task(s: &mut State, id: String) {
    s.current_task = Some(id.clone());
    s.request(move |core| {
        Ok(Update {
            detail: Some((id.clone(), core.store.task_detail(&id)?)),
            ..Update::default()
        })
    });
}

fn blank_task(s: &State, project: &str) -> Task {
    Task {
        id: String::new(),
        project_id: project.into(),
        title: String::new(),
        description: String::new(),
        status: s
            .data
            .workflows
            .iter()
            .find(|state| state.name == "Todo")
            .or_else(|| s.data.workflows.first())
            .map(|state| state.name.clone())
            .unwrap_or_default(),
        priority: "Medium".into(),
        assignee: "Unassigned".into(),
        label: String::new(),
        due_date: String::new(),
        blocked: false,
        block_reason: String::new(),
        next_action: String::new(),
    }
}

pub(super) fn new_task(s: &mut State, project: &str) {
    dialogs::edit_task(s, blank_task(s, project), None);
}

pub(in crate::ui) fn task_from_session(s: &mut State, session: &Session) {
    if session.task_id.is_some() {
        s.notice = Some("Unlink this session from its current task first".into());
        return;
    }
    let mut task = blank_task(s, &session.project_id);
    task.title = session.title.clone();
    task.description = session.notes.clone();
    task.next_action = session.next_action.clone();
    s.set_view(View::Tasks);
    dialogs::edit_task(s, task, Some(session.id.clone()));
}

fn task_detail(s: &State, task: &Task, p: Paint) -> El {
    let edit = task.clone();
    let launch = task.id.clone();
    let remove = task.id.clone();
    let check = task.id.clone();
    let note = task.id.clone();
    let header = row()
        .w_full()
        .center_y()
        .gap(4.0)
        .child(
            label(&task.id, 13.0, 600.0, p.muted())
                .font(rune::TextStyle::new(13.0, 600.0).mono())
                .grow(1.0),
        )
        .child(small_action(
            p,
            &icons::CHEVRON_LEFT,
            "Previous task",
            |s, _| shift_task(s, -1),
        ))
        .child(small_action(
            p,
            &icons::CHEVRON_RIGHT,
            "Next task",
            |s, _| shift_task(s, 1),
        ))
        .child(small_action(
            p,
            if s.expanded_task {
                &icons::COLLAPSE
            } else {
                &icons::EXPAND
            },
            if s.expanded_task {
                "Restore detail width"
            } else {
                "Expand task detail"
            },
            |s, _| s.expanded_task = !s.expanded_task,
        ))
        .child(small_action(
            p,
            &icons::CLOSE,
            "Close task detail",
            |s, _| s.current_task = None,
        ));

    let mut meta_pills = row()
        .center_y()
        .gap(6.0)
        .scroll_x()
        .child(
            StatusPill::new(&task.status)
                .tone(Tone::Muted)
                .dot(true)
                .build(p)
                .key("detail-status"),
        )
        .child(
            StatusPill::new(&task.priority)
                .tone(match task.priority.as_str() {
                    "Urgent" => Tone::Danger,
                    "High" => Tone::Warning,
                    _ => Tone::Muted,
                })
                .build(p),
        )
        .child(StatusPill::new(&task.assignee).tone(Tone::Muted).build(p));
    if !task.label.is_empty() {
        meta_pills = meta_pills.child(design::pill(p, &task.label, Tone::Neutral));
    }

    let mut body = col()
        .key("task-detail-body")
        .w_full()
        .gap(16.0)
        .child(
            label(&task.title, 22.0, 650.0, p.text())
                .key("detail-title")
                .wrap(),
        )
        .child(
            row()
                .key("detail-actions")
                .center_y()
                .gap(7.0)
                .child(
                    Button::new("Start task")
                        .icon(&icons::TERMINAL)
                        .tone(ButtonTone::Primary)
                        .size(ButtonSize::Regular)
                        .on_press(move |s: &mut State| {
                            s.dialog = Some(Dialog::new(
                                Form::StartTask(launch.clone()),
                                &["codex", "", "terminal"],
                            ))
                        })
                        .build(p),
                )
                .child(outline_button(p, "Edit", move |s, _| {
                    dialogs::edit_task(s, edit.clone(), None)
                }))
                .child(el().grow(1.0))
                .child(icon_button(p, &icons::TRASH, "Delete task", move |s, _| {
                    s.dialog = Some(Dialog::new(Form::DeleteTask(remove.clone()), &[]))
                })),
        )
        .child(meta_pills.key("detail-meta"));

    if task.blocked {
        body = body.child(
            Callout::danger("detail-blocked", "Blocked")
                .description(if task.block_reason.is_empty() {
                    "No blocker reason recorded."
                } else {
                    &task.block_reason
                })
                .build(p)
                .key("detail-blocked"),
        );
    }
    if !task.description.is_empty() {
        body = body.child(
            Markdown::new(task.description.clone())
                .build(p.k)
                .key("detail-description"),
        );
    }
    if !task.next_action.is_empty() {
        body = body.child(
            Callout::info("detail-next-action", "Next action")
                .description(&task.next_action)
                .build(p)
                .key("detail-next-action"),
        );
    }

    body = body.child(divider_h(p).key("detail-div-criteria")).child(
        row()
            .key("detail-criteria-header")
            .center_y()
            .gap(5.0)
            .child(label("Acceptance criteria", 13.0, 650.0, p.text()).grow(1.0))
            .child(small_action(
                p,
                &icons::PLUS,
                "Add criterion",
                move |s, _| s.dialog = Some(Dialog::new(Form::Check(check.clone()), &[""])),
            )),
    );
    if let Some((id, detail)) = &s.detail
        && id == &task.id
    {
        if detail.checks.is_empty() {
            body = body.child(
                label("No criteria yet.", 12.0, 440.0, p.faint()).key("detail-criteria-empty"),
            );
        }
        for item in &detail.checks {
            let (id, check) = (id.clone(), item.id.clone());
            let (remove_id, remove_check) = (id.clone(), check.clone());
            let done = item.done;
            body = body.child(
                row()
                    .key(format!("check-{}", item.id))
                    .w_full()
                    .center_y()
                    .gap(6.0)
                    .child(
                        Checkbox::new(done)
                            .label(&item.text)
                            .on_toggle(move |s: &mut State| {
                                set_check(s, id.clone(), check.clone(), Some(!done));
                            })
                            .build(p.k)
                            .grow(1.0)
                            .min_w(0.0),
                    )
                    .child(small_action(
                        p,
                        &icons::CLOSE,
                        "Remove criterion",
                        move |s, _| set_check(s, remove_id.clone(), remove_check.clone(), None),
                    )),
            );
        }
    }

    let link_task = task.id.clone();
    let link_project = task.project_id.clone();
    body = body.child(divider_h(p).key("detail-div-sessions")).child(
        row()
            .key("detail-sessions-header")
            .w_full()
            .center_y()
            .gap(7.0)
            .child(label("Agent sessions", 13.0, 650.0, p.text()).grow(1.0))
            .child(
                outline_button(p, "Link existing…", move |s, tx| {
                    let entries: Vec<_> = s
                        .data
                        .sessions
                        .iter()
                        .filter(|session| {
                            session.project_id == link_project
                                && session.task_id.is_none()
                                && !session.archived
                                && (crate::agent::is_provider(&session.preset)
                                    || session.native_provider.is_some())
                        })
                        .map(|session| (session.id.clone(), session.title.clone()))
                        .collect();
                    if entries.is_empty() {
                        s.notice = Some("No unlinked agent sessions in this project".into());
                        return;
                    }
                    let task = link_task.clone();
                    dialogs::picker(
                        s,
                        tx,
                        "link-existing-agent",
                        "",
                        entries,
                        move |s, id, _| {
                            s.change(move |core| core.store.link_session(&id, Some(&task)));
                        },
                    );
                })
                .key("link-existing-agent"),
            ),
    );
    let linked_sessions: Vec<_> = s
        .data
        .sessions
        .iter()
        .filter(|session| session.task_id.as_ref() == Some(&task.id))
        .collect();
    if linked_sessions.is_empty() {
        body = body.child(
            label("No sessions linked yet.", 12.0, 440.0, p.faint()).key("detail-sessions-empty"),
        );
    } else {
        for session in linked_sessions {
            body = body.child(session_row(s, session, false, p));
        }
    }
    if let Some(last) = s
        .data
        .sessions
        .iter()
        .filter(|session| session.task_id.as_ref() == Some(&task.id) && !session.archived)
        .max_by_key(|session| &session.last_used)
    {
        let id = last.id.clone();
        let running = last.status == "running";
        body = body.child(
            outline_button(p, "Continue last session", move |s, _| {
                if running {
                    s.show_session(id.clone());
                } else {
                    s.dialog = Some(Dialog::new(Form::Restart(id.clone(), true), &["", ""]));
                }
            })
            .key("detail-continue-session"),
        );
    }

    body = body.child(divider_h(p).key("detail-div-notes"));
    if let Some((id, detail)) = &s.detail
        && id == &task.id
    {
        let mut notes_panel = Collapsible::new("Notes", s.show_task_notes)
            .key("task-notes-section")
            .ghost()
            .arrow_always()
            .arrow_start()
            .grow_header()
            .trailing(outline_button(p, "Add note", move |s, _| {
                s.dialog = Some(Dialog::new(Form::Note(note.clone()), &[""]))
            }))
            .on_toggle(|s: &mut State| s.show_task_notes = !s.show_task_notes);
        if detail.notes.is_empty() {
            notes_panel = notes_panel.child(label("No notes yet.", 12.0, 440.0, p.faint()).py(4.0));
        } else {
            for (text, at) in &detail.notes {
                notes_panel = notes_panel.child(
                    col()
                        .gap(3.0)
                        .py(8.0)
                        .px(10.0)
                        .radius(p.m.radii.md)
                        .fill(p.k.c.bg_base)
                        .border(1.0, p.k.c.border_weak)
                        .child(label(text, 12.5, 420.0, p.text()).wrap())
                        .child(label(at, 10.5, 440.0, p.faint())),
                );
            }
        }
        body = body.child(notes_panel.build(p.k));

        let mut activity_panel = Collapsible::new("Activity", s.show_task_activity)
            .key("task-activity-section")
            .ghost()
            .arrow_always()
            .arrow_start()
            .grow_header()
            .on_toggle(|s: &mut State| s.show_task_activity = !s.show_task_activity);
        if detail.activity.is_empty() {
            activity_panel = activity_panel
                .child(label("No activity recorded.", 12.0, 440.0, p.faint()).py(4.0));
        } else {
            for (text, at) in &detail.activity {
                activity_panel = activity_panel.child(
                    row()
                        .gap(8.0)
                        .py(4.0)
                        .center_y()
                        .child(label(text, 12.0, 440.0, p.muted()).wrap().grow(1.0))
                        .child(label(at, 10.0, 440.0, p.faint())),
                );
            }
        }
        body = body.child(activity_panel.build(p.k));
    } else {
        body = body.child(row().center_y().child(el().grow(1.0)).child(outline_button(
            p,
            "Add note",
            move |s, _| s.dialog = Some(Dialog::new(Form::Note(note.clone()), &[""])),
        )));
    }

    col()
        .key("task-detail")
        .w(if s.expanded_task { 780.0 } else { 460.0 })
        .max_w_frac(if s.expanded_task { 0.95 } else { 0.72 })
        .h_full()
        .gap(16.0)
        .padding(p.m.row_px)
        .fill(p.k.c.layer_01)
        .border_sides([0.0, 0.0, 0.0, 1.0], p.k.c.border_muted)
        .child(header)
        .child(divider_h(p))
        .child(scroll("detail-scroll", body))
}

fn shift_task(s: &mut State, offset: isize) {
    let ids: Vec<_> = s
        .data
        .tasks
        .iter()
        .filter(|task| {
            s.scope
                .as_ref()
                .is_some_and(|scope| scope.project == task.project_id)
        })
        .map(|task| task.id.clone())
        .collect();
    if let Some(index) = ids
        .iter()
        .position(|id| s.current_task.as_ref() == Some(id))
    {
        let next = index.saturating_add_signed(offset).min(ids.len() - 1);
        select_task(s, ids[next].clone());
    }
}

fn set_check(s: &mut State, task: String, id: String, done: Option<bool>) {
    s.request(move |core| {
        core.store.set_check(&task, &id, done)?;
        Ok(Update {
            detail: Some((task.clone(), core.store.task_detail(&task)?)),
            ..Update::default()
        })
    });
}
