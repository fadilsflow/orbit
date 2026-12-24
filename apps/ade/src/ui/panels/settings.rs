use super::*;
use crate::agent;
use design::{badge, danger_button, divider_h, icons, keycaps, outline_button};
use rune_kit::{BadgeVariant, Checkbox, ControlSize, KeybindVariant, Progress, SegmentedControl};

pub(in crate::ui) fn settings(s: &State, p: &Palette, k: &Kit) -> El {
    let section = if s.settings_section.is_empty() {
        "Appearance"
    } else {
        &s.settings_section
    };
    let mut body = col()
        .w_full()
        .max_w(820.0)
        .gap(16.0)
        .padding(28.0)
        .child(label(section, 22.0, 650.0, p.ink).key("settings-heading"));
    match section {
        "Appearance" => {
            const THEMES: [&str; 3] = ["system", "light", "dark"];
            let selected = THEMES
                .iter()
                .position(|theme| *theme == s.data.preferences.theme)
                .unwrap_or(0);
            let theme_picker = SegmentedControl::new(&["System", "Light", "Dark"], Some(selected))
                .label("Color theme")
                .on_pick(|s: &mut State, index, _| {
                    s.preferences(move |prefs| prefs.theme = THEMES[index].into());
                })
                .build(k);
            let prefs = &s.data.preferences;
            let typography = format!(
                "{} · {} pt · {:.2}× line height",
                prefs.font_family, prefs.font_size, prefs.line_height
            );
            let card = settings_card(
                p,
                vec![
                    row()
                        .w_full()
                        .center_y()
                        .gap(12.0)
                        .px(16.0)
                        .py(12.0)
                        .child(
                            col()
                                .grow(1.0)
                                .gap(2.0)
                                .child(label("Color theme", 13.0, 620.0, p.ink))
                                .child(label(
                                    "Match macOS or choose a fixed appearance.",
                                    11.5,
                                    440.0,
                                    p.quiet,
                                )),
                        )
                        .child(theme_picker),
                    divider_h(k),
                    card_row(
                        p,
                        k,
                        "Terminal typography",
                        &typography,
                        "Edit…",
                        |s, _| {
                            let p = &s.data.preferences;
                            s.dialog = Some(Dialog::new(
                                Form::Typography,
                                &[
                                    &p.font_family,
                                    &p.font_size.to_string(),
                                    &p.line_height.to_string(),
                                    &p.scrollback.to_string(),
                                ],
                            ));
                        },
                    ),
                ],
            );
            let preview_size = prefs.font_size.clamp(10.0, 22.0);
            let preview_line = (preview_size * prefs.line_height.clamp(1.0, 2.0)).max(14.0);
            let preview_style = rune::TextStyle::new(preview_size, 400.0)
                .mono()
                .lh(preview_line);
            let preview = col()
                .w_full()
                .gap(8.0)
                .child(label("Terminal preview", 12.0, 600.0, p.quiet).px(2.0))
                .child(
                    col()
                        .w_full()
                        .padding(14.0)
                        .radius(10.0)
                        .gap(2.0)
                        .fill(p.canvas)
                        .border(1.0, p.rule)
                        .child(
                            text("raxza@mac orbit % cargo test --workspace")
                                .font(preview_style)
                                .color(p.ink),
                        )
                        .child(
                            text("test result: ok. 8 passed; 0 failed")
                                .font(preview_style)
                                .color(p.green),
                        ),
                );
            body = body.child(card).child(preview);
        }
        "Agent executables" => {
            let mut rows = Vec::new();
            for (index, (id, name)) in PRESETS.iter().enumerate() {
                if index > 0 {
                    rows.push(divider_h(k));
                }
                let config = s
                    .data
                    .preferences
                    .presets
                    .get(*id)
                    .cloned()
                    .unwrap_or_default();
                let resolved = s
                    .data
                    .providers
                    .get(*id)
                    .and_then(|path| path.as_ref())
                    .map(|path| path.display().to_string());
                let is_provider = agent::is_provider(id);
                let found = resolved.is_some();
                let detail = resolved.unwrap_or_else(|| agent::executable(&s.data.preferences, id));
                let id_owned = (*id).to_owned();
                rows.push(
                    row()
                        .w_full()
                        .center_y()
                        .gap(12.0)
                        .px(16.0)
                        .py(11.0)
                        .child(design::mark(design::provider_glyph(id), p.quiet))
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .gap(3.0)
                                .child(
                                    row()
                                        .center_y()
                                        .gap(7.0)
                                        .child(label(*name, 13.0, 620.0, p.ink))
                                        .child(if is_provider {
                                            badge(
                                                k,
                                                if found { "Installed" } else { "Not found" },
                                                if found {
                                                    BadgeVariant::Success
                                                } else {
                                                    BadgeVariant::Warning
                                                },
                                            )
                                        } else {
                                            el()
                                        }),
                                )
                                .child(
                                    label(detail, 11.5, 440.0, p.quiet)
                                        .font(rune::TextStyle::new(11.5, 440.0).mono())
                                        .truncate(),
                                ),
                        )
                        .child(outline_button(k, "Edit", move |s, _| {
                            s.dialog = Some(Dialog::new(
                                Form::Preset(id_owned.clone()),
                                &[&config.executable, &config.args.join("\n")],
                            ));
                        })),
                );
            }
            body = body.child(settings_card(p, rows));
        }
        "Quick commands" => {
            body = body.child(
                row().child(
                    Button::new("Add quick command")
                        .icon(&icons::PLUS)
                        .variant(ButtonVariant::Submit)
                        .control_size(ControlSize::Small)
                        .on_press(|s: &mut State| {
                            s.dialog = Some(Dialog::new(Form::Quick(None), &["", ""]))
                        })
                        .build(k),
                ),
            );
            if s.data.commands.is_empty() {
                body = body.child(settings_card(
                    p,
                    vec![
                        label("No quick commands configured yet.", 12.5, 440.0, p.quiet)
                            .padding(16.0),
                    ],
                ));
            } else {
                let mut rows = Vec::new();
                for (index, command) in s.data.commands.iter().enumerate() {
                    if index > 0 {
                        rows.push(divider_h(k));
                    }
                    let entry = command.clone();
                    let id = command.id.clone();
                    rows.push(
                        row()
                            .w_full()
                            .center_y()
                            .gap(8.0)
                            .px(16.0)
                            .py(11.0)
                            .child(
                                col()
                                    .grow(1.0)
                                    .min_w(0.0)
                                    .gap(3.0)
                                    .child(label(&command.label, 13.0, 620.0, p.ink))
                                    .child(
                                        label(&command.command, 11.5, 440.0, p.quiet)
                                            .font(rune::TextStyle::new(11.5, 440.0).mono())
                                            .truncate(),
                                    ),
                            )
                            .child(outline_button(k, "Edit", move |s, _| {
                                s.dialog = Some(Dialog::new(
                                    Form::Quick(Some(entry.clone())),
                                    &[&entry.label, &entry.command],
                                ));
                            }))
                            .child(danger_button(k, "Delete", move |s, _| {
                                let id = id.clone();
                                s.change(move |core| core.store.delete_command(&id));
                            })),
                    );
                }
                body = body.child(settings_card(p, rows));
            }
        }
        "Keyboard shortcuts" => {
            let mut rows = Vec::new();
            for (index, (action, default)) in crate::domain::SHORTCUTS.iter().enumerate() {
                if index > 0 {
                    rows.push(divider_h(k));
                }
                let value = s
                    .data
                    .preferences
                    .shortcuts
                    .get(*action)
                    .map_or(*default, String::as_str)
                    .to_owned();
                let edit_value = value.clone();
                let action_id = (*action).to_owned();
                rows.push(
                    row()
                        .w_full()
                        .center_y()
                        .gap(12.0)
                        .px(16.0)
                        .py(9.0)
                        .child(label(shortcut_name(action), 13.0, 560.0, p.ink).grow(1.0))
                        .child(if value.is_empty() {
                            label("Unassigned", 11.5, 440.0, p.faint)
                        } else {
                            keycaps(k, &value, KeybindVariant::Neutral)
                        })
                        .child(outline_button(k, "Edit", move |s, _| {
                            s.dialog = Some(Dialog::new(
                                Form::Shortcut(action_id.clone()),
                                &[&edit_value],
                            ))
                        })),
                );
            }
            body = body.child(settings_card(p, rows));
        }
        "Local history" => {
            let resume = s.data.preferences.resume_sessions_on_launch;
            body = body.child(settings_card(
                p,
                vec![
                    row()
                        .w_full()
                        .center_y()
                        .gap(12.0)
                        .px(16.0)
                        .py(12.0)
                        .child(
                            col()
                                .grow(1.0)
                                .min_w(0.0)
                                .gap(2.0)
                                .child(label("Continue sessions after relaunch", 13.0, 620.0, p.ink))
                                .child(
                                    label(
                                        "Resume running agents with their exact native session and reopen shells in their last folder with saved scrollback.",
                                        11.5,
                                        440.0,
                                        p.quiet,
                                    )
                                    .wrap(),
                                ),
                        )
                        .child(
                            Checkbox::new(resume)
                                .label("Enabled")
                                .on_toggle(|s: &mut State| {
                                    s.preferences(|prefs| {
                                        prefs.resume_sessions_on_launch =
                                            !prefs.resume_sessions_on_launch
                                    });
                                })
                                .build(k)
                                .key("setting-continue-sessions"),
                        ),
                    divider_h(k),
                    row()
                        .w_full()
                        .center_y()
                        .gap(12.0)
                        .px(16.0)
                        .py(12.0)
                        .child(
                            col()
                                .grow(1.0)
                                .gap(2.0)
                                .child(label("Exited session scrollback", 13.0, 620.0, p.ink))
                                .child(label(
                                    "Terminal output stays private in your local Orbit SQLite database.",
                                    11.5,
                                    440.0,
                                    p.quiet,
                                )),
                        )
                        .child(danger_button(k, "Clear…", |s, _| {
                            s.dialog = Some(Dialog::new(Form::ClearScrollback, &[]))
                        })),
                ],
            ));
        }
        _ => {}
    }
    scroll("settings-content", body)
}

fn settings_card(p: &Palette, children: Vec<El>) -> El {
    let mut card = col()
        .w_full()
        .radius(10.0)
        .fill(p.surface)
        .border(1.0, p.rule);
    for child in children {
        card = card.child(child);
    }
    card
}

fn card_row(
    p: &Palette,
    k: &Kit,
    title: &str,
    value: &str,
    action: &str,
    press: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    row()
        .w_full()
        .center_y()
        .gap(12.0)
        .px(16.0)
        .py(12.0)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(label(title, 13.0, 620.0, p.ink))
                .child(label(value, 11.5, 440.0, p.quiet).truncate()),
        )
        .child(outline_button(k, action, press))
}

fn shortcut_name(action: &str) -> &str {
    match action {
        "newSession" => "New terminal",
        "splitRight" => "Split right",
        "splitDown" => "Split down",
        "nextPane" => "Next tab or pane",
        "previousPane" => "Previous tab or pane",
        "closePane" => "Close pane",
        "nextTab" => "Next tab",
        "previousTab" => "Previous tab",
        "selectTab1" => "Select tab 1",
        "selectTab2" => "Select tab 2",
        "selectTab3" => "Select tab 3",
        "selectTab4" => "Select tab 4",
        "selectTab5" => "Select tab 5",
        "selectTab6" => "Select tab 6",
        "selectTab7" => "Select tab 7",
        "selectTab8" => "Select tab 8",
        "selectTab9" => "Select tab 9",
        "workspaceBack" => "Workspace back",
        "workspaceForward" => "Workspace forward",
        "recentTab" => "Recent tab",
        "renameTab" => "Rename tab",
        "zoomIn" => "Zoom in",
        "zoomOut" => "Zoom out",
        "zoomReset" => "Reset zoom",
        "sidebar" => "Toggle sidebar",
        "git" => "Toggle right sidebar",
        "settings" => "Settings",
        "search" => "Find in terminal",
        "maximize" => "Maximize pane",
        "fullscreen" => "Toggle full screen",
        "palette" => "Command palette",
        _ => action,
    }
}

pub(in crate::ui) fn control(s: &State, p: &Palette, k: &Kit) -> El {
    let mut rows = Vec::new();
    let projects: Vec<_> = s
        .data
        .projects
        .iter()
        .filter(|project| !project.archived)
        .collect();
    for (index, project) in projects.iter().enumerate() {
        if index > 0 {
            rows.push(divider_h(k));
        }
        let tasks = s
            .data
            .tasks
            .iter()
            .filter(|task| task.project_id == project.id)
            .collect::<Vec<_>>();
        let completed = tasks
            .iter()
            .filter(|task| {
                s.data
                    .workflows
                    .iter()
                    .any(|state| state.closed && state.name == task.status)
            })
            .count();
        let total = tasks.len();
        let summary = if total == 0 {
            "Completed tasks · N/A".into()
        } else {
            format!("Completed tasks · {completed}/{total}")
        };
        let id = project.id.clone();
        let progress = (total > 0).then(|| {
            Progress::new(Some(completed as f32 / total as f32))
                .build(k)
                .label(format!("{} task progress", project.name))
                .w(120.0)
        });
        let mut item = row()
            .w_full()
            .center_y()
            .gap(12.0)
            .px(16.0)
            .py(12.0)
            .child(design::mark(&icons::FOLDER, p.accent))
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(3.0)
                    .child(label(&project.name, 13.0, 620.0, p.ink).truncate())
                    .child(label(summary, 11.5, 440.0, p.quiet)),
            );
        if let Some(bar) = progress {
            item = item.child(bar);
        }
        item = item.child(outline_button(k, "Open tasks", move |s, _| {
            s.set_view(View::Tasks);
            s.select(Scope {
                project: id.clone(),
                worktree: None,
            });
        }));
        rows.push(item);
    }
    let panel = col()
        .w_full()
        .max_w(820.0)
        .gap(16.0)
        .padding(28.0)
        .child(
            col()
                .gap(4.0)
                .child(label("Local projects", 22.0, 650.0, p.ink))
                .child(label(
                    "Metadata stays local until central control plane sync is enabled.",
                    12.5,
                    440.0,
                    p.quiet,
                )),
        )
        .child(if rows.is_empty() {
            settings_card(
                p,
                vec![label("No active projects yet.", 12.5, 440.0, p.quiet).padding(16.0)],
            )
        } else {
            settings_card(p, rows)
        });
    scroll("control-center", panel)
}
