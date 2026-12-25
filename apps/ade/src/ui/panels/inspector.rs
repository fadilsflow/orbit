use std::path::Path;

use super::*;
use anomaly_rune_ui::{Button, ButtonSize, ButtonTone, Callout, StatusPill, Tone};
use design::{
    divider_h, icon_button, icon_control, icons, outline_button, search_field, small_action,
};
use rune_kit::shell::SidebarRow;

pub(in crate::ui) fn activity_rail(s: &State, p: Paint) -> El {
    let selected = s.git_is_open().then_some(s.inspector_panel);
    let mut rail = col()
        .key("inspector-rail")
        .w(48.0)
        .h_full()
        .gap(3.0)
        .pt(7.0)
        .pl(6.0)
        .pr(3.0)
        .fill(p.k.c.bg_deep)
        .border_sides([0.0, 0.0, 0.0, 1.0], p.k.c.border_muted);
    for (panel, glyph, title) in [
        (InspectorPanel::Explorer, &icons::FOLDER, "Explorer"),
        (InspectorPanel::Git, &icons::BRANCH, "Git changes"),
        (InspectorPanel::Tasks, &icons::CHECKLIST, "Tasks"),
    ] {
        let button = icon_control(glyph, title)
            .side(38.0)
            .pressed(selected == Some(panel))
            .on_press(move |s: &mut State, _: &mut Tx| {
                let is_current = s.inspector_panel == panel;
                s.inspector_panel = panel;
                if panel == InspectorPanel::Git {
                    s.refresh_git();
                }
                s.set_git_open(!is_current || !s.git_is_open());
            })
            .build(p.k)
            .key(format!("inspector-{panel:?}"));
        rail = rail.child(button);
    }
    rail
}

pub(in crate::ui) fn inspector(s: &State, p: Paint) -> El {
    match s.inspector_panel {
        InspectorPanel::Explorer => explorer(s, p),
        InspectorPanel::Git => git_drawer(s, p),
        InspectorPanel::Tasks => task_inspector(s, p),
    }
}

fn explorer(s: &State, p: Paint) -> El {
    let Some(scope) = &s.scope else {
        return inspector_empty("Select a project to browse files.", p);
    };
    let Some(project) = s
        .data
        .projects
        .iter()
        .find(|project| project.id == scope.project)
    else {
        return inspector_empty("The selected project is unavailable.", p);
    };
    let root = scope.worktree.as_deref().unwrap_or(&project.path);
    let root = match root.canonicalize() {
        Ok(root) => root,
        Err(error) => return inspector_empty(&format!("Cannot open project folder: {error}"), p),
    };
    let query = s.explorer_search.text.trim().to_lowercase();
    let body = match explorer_tree(&root, &root, 0, &query, s, p) {
        Ok(body) => body,
        Err(error) => return inspector_empty(&format!("Cannot read project files: {error}"), p),
    };
    let root_name = root
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("Project");
    col()
        .key("explorer-panel")
        .w_full()
        .h_full()
        .gap(7.0)
        .padding(10.0)
        .child(inspector_header("Explorer", root_name, p))
        .child(
            search_field(p, "Filter files…", &s.explorer_search, |s| {
                &mut s.explorer_search
            })
            .key("explorer-search"),
        )
        .child(divider_h(p))
        .child(scroll("explorer-files", body).grow(1.0).min_h(0.0))
}

fn explorer_tree(
    root: &Path,
    directory: &Path,
    depth: usize,
    query: &str,
    state: &State,
    p: Paint,
) -> anyhow::Result<El> {
    let mut entries = std::fs::read_dir(directory)?.collect::<std::io::Result<Vec<_>>>()?;
    entries.sort_by_key(|entry| {
        let is_file = !entry.file_type().is_ok_and(|kind| kind.is_dir());
        (is_file, entry.file_name().to_string_lossy().to_lowercase())
    });
    let mut tree = col().w_full().gap(1.0);
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !query.is_empty() && !name.to_lowercase().contains(query) {
            continue;
        }
        let path = entry.path();
        let is_directory = entry.file_type()?.is_dir();
        let expanded = state.explorer_expanded.contains(&path);
        let git_mark = state.git.as_ref().and_then(|status| {
            let relative = path.strip_prefix(root).ok()?.to_str()?;
            status
                .files
                .iter()
                .find(|file| file.path == relative)
                .map(|file| {
                    if file.staged != ' ' && file.staged != '?' {
                        file.staged
                    } else if file.unstaged != ' ' {
                        file.unstaged
                    } else {
                        '?'
                    }
                })
        });
        let color = match git_mark {
            Some('A' | '?') => p.success(),
            Some('D' | 'U') => p.danger(),
            Some('M') => p.warning(),
            _ if is_directory => p.accent(),
            _ => p.muted(),
        };
        let row_path = path.clone();
        let mut entry_row = SidebarRow::new(&name)
            .height(p.m.row_h_compact)
            .depth(depth.min(u8::MAX as usize) as u8)
            .trailing(
                git_mark
                    .map(|mark| label(mark.to_string(), 11.0, 680.0, color).w(18.0).center())
                    .unwrap_or_else(el),
            )
            .selected(state.active_file_tab.as_deref() == Some(&format!("file:{}", path.display())))
            .on_select(move |state: &mut State, _| {
                if is_directory {
                    if !state.explorer_expanded.remove(&row_path) {
                        state.explorer_expanded.insert(row_path.clone());
                    }
                } else {
                    state.open_file(row_path.clone());
                }
            });
        if is_directory {
            entry_row = entry_row.avatar(design::mark(
                if expanded {
                    &icons::CHEVRON_DOWN
                } else {
                    &icons::CHEVRON_RIGHT
                },
                p.faint(),
            ));
        } else {
            entry_row = entry_row.icon(rune_kit::file_icon(&name));
        }
        let entry_row = entry_row
            .build(p.k)
            .expanded(expanded)
            .key(format!("explorer-entry-{}", path.display()))
            .help(if is_directory {
                "Expand or collapse folder"
            } else {
                "Open read-only tab"
            });
        tree = tree.child(entry_row);
        if is_directory && expanded {
            tree = tree.child(explorer_tree(root, &path, depth + 1, query, state, p)?);
        }
    }
    Ok(tree)
}

fn task_inspector(s: &State, p: Paint) -> El {
    let Some(scope) = &s.scope else {
        return col()
            .key("task-inspector")
            .w_full()
            .h_full()
            .gap(10.0)
            .padding(10.0)
            .child(inspector_header("Tasks", "Quick access", p))
            .child(divider_h(p))
            .child(
                label(
                    "Select a project to manage its tasks here.",
                    12.0,
                    440.0,
                    p.muted(),
                )
                .wrap()
                .py(12.0),
            );
    };
    let project = s
        .data
        .projects
        .iter()
        .find(|project| project.id == scope.project);
    let tasks: Vec<_> = s
        .data
        .tasks
        .iter()
        .filter(|task| task.project_id == scope.project)
        .filter(|task| {
            let query = s.task_search.text.trim().to_lowercase();
            query.is_empty()
                || task.title.to_lowercase().contains(&query)
                || task.id.to_lowercase().contains(&query)
        })
        .collect();
    let project_id = scope.project.clone();
    let mut panel = col()
        .key("task-inspector")
        .w_full()
        .h_full()
        .gap(p.m.label_gap)
        .padding(p.m.row_py)
        .child(inspector_header(
            "Tasks",
            project.map_or("Project work", |project| &project.name),
            p,
        ))
        .child(
            row()
                .center_y()
                .gap(6.0)
                .child(label(format!("{} tasks", tasks.len()), 12.0, 500.0, p.muted()).grow(1.0))
                .child(
                    Button::new("New")
                        .icon(&icons::PLUS)
                        .tone(ButtonTone::Primary)
                        .size(ButtonSize::Regular)
                        .on_press(move |s: &mut State| tasks::new_task(s, &project_id))
                        .build(p)
                        .key("inspector-new-task"),
                ),
        )
        .child(
            search_field(p, "Find a task…", &s.task_search, |s| &mut s.task_search)
                .key("inspector-task-search"),
        )
        .child(divider_h(p));

    let mut list = col().w_full().gap(4.0);
    for task in tasks.iter().take(50) {
        let id = task.id.clone();
        let selected = s.current_task.as_deref() == Some(task.id.as_str());
        list = list.child(
            col()
                .key(format!("inspector-task-{}", task.id))
                .w_full()
                .gap(6.0)
                .padding(p.m.row_py)
                .radius(p.m.radii.md)
                .fill(if selected {
                    p.k.c.layer_03
                } else {
                    p.k.c.layer_01
                })
                .border(
                    1.0,
                    if selected {
                        p.accent().alpha(0.5)
                    } else {
                        p.k.c.border_weak
                    },
                )
                .on_press(move |s: &mut State, _: &mut Tx| tasks::select_task(s, id.clone()))
                .child(label(&task.title, 13.0, 560.0, p.text()).wrap().max_h(42.0))
                .child(
                    row()
                        .center_y()
                        .gap(6.0)
                        .child(
                            label(&task.id, 11.0, 500.0, p.faint())
                                .font(rune::TextStyle::new(11.0, 500.0).mono())
                                .grow(1.0),
                        )
                        .child(if task.blocked {
                            StatusPill::new("Blocked")
                                .tone(Tone::Danger)
                                .dot(true)
                                .compact(true)
                                .build(p)
                        } else {
                            StatusPill::new(&task.status)
                                .tone(Tone::Muted)
                                .compact(true)
                                .build(p)
                        }),
                ),
        );
    }
    if tasks.is_empty() {
        list = list.child(
            col()
                .w_full()
                .padding(16.0)
                .gap(6.0)
                .child(label(
                    if s.task_search.text.trim().is_empty() {
                        "Nothing queued yet"
                    } else {
                        "No matching tasks"
                    },
                    13.0,
                    560.0,
                    p.text(),
                ))
                .child(
                    label(
                        "Create a task or adjust your search.",
                        12.0,
                        440.0,
                        p.muted(),
                    )
                    .wrap(),
                ),
        );
    }
    panel = panel.child(scroll("inspector-task-list", list).grow(1.0).min_h(0.0));

    if let Some(task) = s.current_task.as_ref().and_then(|id| {
        s.data
            .tasks
            .iter()
            .find(|task| &task.id == id && task.project_id == scope.project)
    }) {
        let edit = task.clone();
        let task_id = task.id.clone();
        let mut actions = row()
            .w_full()
            .center_y()
            .gap(5.0)
            .child(outline_button(p, "Edit", move |s, _| {
                dialogs::edit_task(s, edit.clone(), None)
            }))
            .child(icon_button(
                p,
                &icons::SETTINGS_GEAR,
                "Task actions",
                move |s, tx| {
                    let id = task_id.clone();
                    let mut choices = vec![
                        ("note".into(), "Add note…".into()),
                        ("delete".into(), "Delete task…".into()),
                    ];
                    choices.extend(s.data.workflows.iter().map(|state| {
                        (
                            format!("status:{}", state.name),
                            format!("Move to {}", state.name),
                        )
                    }));
                    dialogs::picker(
                        s,
                        tx,
                        "inspector-task-actions",
                        "",
                        choices,
                        move |s, action, _| {
                            if action == "note" {
                                s.dialog = Some(Dialog::new(Form::Note(id.clone()), &[""]))
                            } else if action == "delete" {
                                s.dialog = Some(Dialog::new(Form::DeleteTask(id.clone()), &[]))
                            } else if let Some(status) = action.strip_prefix("status:") {
                                let (id, status) = (id.clone(), status.to_owned());
                                s.change(move |core| {
                                    let mut task = core.store.task(&id)?;
                                    task.status = status;
                                    core.store.save_task(&task)?;
                                    Ok(())
                                });
                            }
                        },
                    );
                },
            ))
            .child(el().grow(1.0));
        let start_id = task.id.clone();
        let session = s
            .data
            .sessions
            .iter()
            .filter(|session| session.task_id.as_ref() == Some(&task.id) && !session.archived)
            .max_by_key(|session| &session.last_used);
        if let Some(session) = session {
            let session_id = session.id.clone();
            let running = session.status == "running";
            actions = actions.child(outline_button(p, "Continue", move |s, _| {
                if running {
                    s.show_session(session_id.clone());
                } else {
                    s.dialog = Some(Dialog::new(
                        Form::Restart(session_id.clone(), true),
                        &["", ""],
                    ));
                }
            }));
        } else {
            actions = actions.child(
                Button::new("Start")
                    .icon(&icons::TERMINAL)
                    .tone(ButtonTone::Primary)
                    .size(ButtonSize::Regular)
                    .on_press(move |s: &mut State| {
                        s.dialog = Some(Dialog::new(
                            Form::StartTask(start_id.clone()),
                            &["codex", "", "terminal"],
                        ))
                    })
                    .build(p),
            );
        }
        panel = panel
            .child(divider_h(p))
            .child(label(&task.title, 13.0, 620.0, p.text()).wrap())
            .child(actions);
        if task.blocked {
            panel = panel.child(
                Callout::danger(
                    "task-inspector-blocked",
                    if task.block_reason.is_empty() {
                        "Blocked"
                    } else {
                        &task.block_reason
                    },
                )
                .description("This task has an open blocker.")
                .build(p),
            );
        }
        if !task.next_action.is_empty() {
            panel = panel
                .child(label("Next", 11.0, 650.0, p.muted()))
                .child(label(&task.next_action, 12.0, 440.0, p.text()).wrap());
        }
    }
    panel.child(divider_h(p)).child(
        small_action(
            p,
            &icons::ARROW_RIGHT,
            "Open full task workspace",
            |s, _| s.set_view(View::Tasks),
        )
        .key("open-task-workspace"),
    )
}

fn inspector_header(title: &str, subtitle: &str, p: Paint) -> El {
    row()
        .w_full()
        .center_y()
        .gap(6.0)
        .child(label(title, 14.0, 640.0, p.k.c.text_strong).grow(1.0))
        .child(
            label(subtitle, 11.0, 450.0, p.faint())
                .truncate()
                .max_w(140.0),
        )
        .child(small_action(p, &icons::CLOSE, "Close inspector", |s, _| {
            s.set_git_open(false)
        }))
}

fn inspector_empty(message: &str, p: Paint) -> El {
    col()
        .w_full()
        .h_full()
        .padding(16.0)
        .gap(p.m.label_gap)
        .child(label("Explorer", 14.0, 640.0, p.k.c.text_strong))
        .child(label(message, 13.0, 440.0, p.muted()).wrap())
}
