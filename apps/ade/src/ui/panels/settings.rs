use super::*;
use crate::{agent, chat::provider as chat_provider};
use anomaly_rune_ui::{
    AboutPane, Button, ButtonSize, ButtonTone, Channel, EmptyState, PermissionChecklist,
    PermissionRow, PermissionStatus, Reserved, Segmented, SettingsRow, SettingsSection,
    ShortcutRecorder, StatusPill, Tone,
};
use rune::{El, Icon, Shortcut, Tx, col, row, text};
use rune_kit::Progress;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::ui) enum SettingsPane {
    #[default]
    Appearance,
    Executables,
    QuickCommands,
    Shortcuts,
    History,
    Permissions,
    About,
}

impl SettingsPane {
    pub(in crate::ui) const ALL: [Self; 7] = [
        Self::Appearance,
        Self::Executables,
        Self::QuickCommands,
        Self::Shortcuts,
        Self::History,
        Self::Permissions,
        Self::About,
    ];

    pub(in crate::ui) const fn key(self) -> &'static str {
        match self {
            Self::Appearance => "appearance",
            Self::Executables => "executables",
            Self::QuickCommands => "quick-commands",
            Self::Shortcuts => "shortcuts",
            Self::History => "history",
            Self::Permissions => "permissions",
            Self::About => "about",
        }
    }

    pub(in crate::ui) const fn title(self) -> &'static str {
        match self {
            Self::Appearance => "Appearance",
            Self::Executables => "Agent executables",
            Self::QuickCommands => "Quick commands",
            Self::Shortcuts => "Keyboard shortcuts",
            Self::History => "Local history",
            Self::Permissions => "Permissions",
            Self::About => "About",
        }
    }

    pub(in crate::ui) fn icon(self) -> &'static Icon {
        match self {
            Self::Appearance => &icons::APPEARANCE,
            Self::Executables => &icons::PROVIDERS,
            Self::QuickCommands => &icons::TERMINAL,
            Self::Shortcuts => &rune_kit::glyphs::KEYBOARD,
            Self::History => &icons::ARCHIVE,
            Self::Permissions => &icons::SHIELD,
            Self::About => &icons::INFO,
        }
    }
}

pub(in crate::ui) fn settings_page(s: &State, p: Paint) -> El {
    let sections = match s.settings_pane {
        SettingsPane::Appearance => appearance(s, p),
        SettingsPane::Executables => executables(s, p),
        SettingsPane::QuickCommands => quick_commands(s, p),
        SettingsPane::Shortcuts => shortcuts(s, p),
        SettingsPane::History => history(s, p),
        SettingsPane::Permissions => permissions(s, p),
        SettingsPane::About => about(s, p),
    };
    col()
        .key("settings-pane")
        .w_full()
        .gap(p.m.section_gap)
        .transition(rune::Transition::none())
        .children(sections)
}

fn appearance(s: &State, p: Paint) -> Vec<El> {
    const THEMES: [&str; 3] = ["system", "light", "dark"];
    let selected = THEMES
        .iter()
        .position(|theme| *theme == s.data.preferences.theme)
        .unwrap_or(0);
    let theme_picker = Segmented::new("theme-switch", &["System", "Light", "Dark"], Some(selected))
        .label("Color theme")
        .on_pick(|s: &mut State, index, tx: &mut Tx| {
            let theme = THEMES[index];
            s.data.preferences.theme = theme.into();
            tx.set_color_scheme(color_scheme(theme));
            s.preferences(move |prefs| prefs.theme = theme.into());
        })
        .build(p);
    let prefs = &s.data.preferences;
    let typography = format!(
        "{} · {} pt · {:.2}× line height · {} lines scrollback",
        prefs.font_family, prefs.font_size, prefs.line_height, prefs.scrollback
    );
    let preview_size = prefs.font_size.clamp(10.0, 22.0);
    let preview_line = (preview_size * prefs.line_height.clamp(1.0, 2.0)).max(14.0);
    let preview_style = rune::TextStyle::new(preview_size, 400.0)
        .mono()
        .lh(preview_line);
    let preview = p
        .surface(
            col()
                .key("terminal-preview")
                .w_full()
                .gap(2.0)
                .px(p.m.row_px)
                .py(p.m.row_py),
        )
        .child(
            text("raxza@mac orbit % cargo test --workspace")
                .font(preview_style)
                .color(p.text()),
        )
        .child(
            text("test result: ok. 8 passed; 0 failed")
                .font(preview_style)
                .color(p.success()),
        );
    let section = SettingsSection::new("appearance-section", "Theme and terminal")
        .row(
            SettingsRow::new("theme", "Color theme")
                .icon(&icons::APPEARANCE)
                .description("Match macOS or choose a fixed appearance.")
                .control(theme_picker)
                .build(p),
        )
        .row(
            SettingsRow::new("typography", "Terminal typography")
                .icon(&icons::TERMINAL)
                .description(typography)
                .link(|s: &mut State, _| {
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
                })
                .build(p),
        )
        .below(
            SettingsSection::new("appearance-preview", "Terminal preview")
                .caption("Live sample at your configured size and line height")
                .row(preview)
                .build(p),
        )
        .build(p);
    vec![section]
}

fn executables(s: &State, p: Paint) -> Vec<El> {
    let mut section = SettingsSection::new("agent-executables", "Provider CLIs")
        .caption("Official CLIs run in system PTYs. Orbit never wraps their conversations.");
    for (id, name) in PRESETS {
        let resolved = s
            .data
            .providers
            .get(id)
            .and_then(|path| path.as_ref())
            .map(|path| path.display().to_string());
        let is_provider = agent::is_provider(id);
        let found = resolved.is_some();
        let detail = resolved.unwrap_or_else(|| agent::executable(&s.data.preferences, id));
        let id_for_edit = id.to_owned();
        let mut row_builder = SettingsRow::new(format!("agent-{id}"), name)
            .icon(design::provider_glyph(id))
            .description(detail)
            .control(
                Button::new("Edit")
                    .tone(ButtonTone::Neutral)
                    .size(ButtonSize::Regular)
                    .on_press(move |s: &mut State| {
                        let config = s
                            .data
                            .preferences
                            .presets
                            .get(&id_for_edit)
                            .cloned()
                            .unwrap_or_default();
                        s.dialog = Some(Dialog::new(
                            Form::Preset(id_for_edit.clone()),
                            &[&config.executable, &config.args.join("\n")],
                        ));
                    })
                    .build(p),
            );
        if is_provider {
            row_builder = row_builder.tag(
                StatusPill::new(if found { "Installed" } else { "Not found" })
                    .tone(if found { Tone::Success } else { Tone::Warning })
                    .compact(true)
                    .build(p),
            );
        }
        section = section.row(row_builder.build(p));
    }
    let mut chat = SettingsSection::new("chat-executables", "Agent Chat launchers")
        .caption("Native Agent Chat connects to each provider over ACP. Clear the executable to restore the default launcher.");
    for (id, name) in PRESETS {
        if !agent::is_provider(id) {
            continue;
        }
        let (binary, args) = chat_provider::command_spec(&s.data.preferences, id)
            .unwrap_or_else(|_| (String::new(), Vec::new()));
        let installed = !binary.is_empty() && agent::resolve(&binary).is_some();
        let command = if args.is_empty() {
            binary.clone()
        } else {
            format!("{binary} {}", args.join(" "))
        };
        let id_for_edit = id.to_owned();
        chat = chat.row(
            SettingsRow::new(format!("chat-agent-{id}"), format!("{name} · ACP"))
                .icon(design::provider_glyph(id))
                .description(if command.is_empty() {
                    "Not configured".into()
                } else {
                    command
                })
                .tag(
                    StatusPill::new(if installed { "Ready" } else { "Not found" })
                        .tone(if installed {
                            Tone::Success
                        } else {
                            Tone::Warning
                        })
                        .compact(true)
                        .build(p),
                )
                .control(
                    Button::new("Edit")
                        .tone(ButtonTone::Neutral)
                        .size(ButtonSize::Regular)
                        .on_press(move |s: &mut State| {
                            let (binary, args) =
                                chat_provider::command_spec(&s.data.preferences, &id_for_edit)
                                    .unwrap_or_default();
                            s.dialog = Some(Dialog::new(
                                Form::ChatAgent(id_for_edit.clone()),
                                &[&binary, &args.join("\n")],
                            ));
                        })
                        .build(p),
                )
                .build(p),
        );
    }
    vec![section.build(p), chat.build(p)]
}

fn quick_commands(s: &State, p: Paint) -> Vec<El> {
    let add = Button::new("Add quick command")
        .tone(ButtonTone::Primary)
        .size(ButtonSize::Regular)
        .icon(&icons::PLUS)
        .on_press(|s: &mut State| s.dialog = Some(Dialog::new(Form::Quick(None), &["", ""])))
        .build(p)
        .key("add-quick-command");
    if s.data.commands.is_empty() {
        return vec![
            SettingsSection::new("quick-commands", "Saved commands")
                .caption("Reusable shell commands available from the palette and launch menu.")
                .accessory(add)
                .build(p),
            EmptyState::new(
                "quick-commands-empty",
                &icons::TERMINAL,
                "No quick commands yet",
            )
            .description(
                "Add a command to run it from the command palette or a project's launch menu.",
            )
            .build(p),
        ];
    }
    let mut section = SettingsSection::new("quick-commands", "Saved commands")
        .caption("Reusable shell commands available from the palette and launch menu.")
        .accessory(add);
    for command in &s.data.commands {
        let entry = command.clone();
        let id = command.id.clone();
        section = section.row(
            SettingsRow::new(
                format!("quick-command-{}", command.id),
                command.label.clone(),
            )
            .icon(&icons::TERMINAL)
            .description(command.command.clone())
            .control(
                row()
                    .center_y()
                    .gap(4.0)
                    .child(
                        Button::new("Edit")
                            .tone(ButtonTone::Neutral)
                            .size(ButtonSize::Regular)
                            .on_press(move |s: &mut State| {
                                s.dialog = Some(Dialog::new(
                                    Form::Quick(Some(entry.clone())),
                                    &[&entry.label, &entry.command],
                                ));
                            })
                            .build(p),
                    )
                    .child(
                        Button::new("Delete")
                            .tone(ButtonTone::Danger)
                            .size(ButtonSize::Regular)
                            .on_press(move |s: &mut State| {
                                let id = id.clone();
                                s.change(move |core| core.store.delete_command(&id));
                            })
                            .build(p),
                    ),
            )
            .build(p),
        );
    }
    vec![section.build(p)]
}

fn shortcuts(s: &State, p: Paint) -> Vec<El> {
    let mut section = SettingsSection::new("keyboard-shortcuts", "Application shortcuts")
        .caption("Press a recorder to capture a chord. Esc cancels and Backspace clears.");
    for (index, (action, default)) in crate::domain::SHORTCUTS.iter().enumerate() {
        let state = s.shortcut_recorders.states[index].clone();
        let change_action = action.to_string();
        let recorder = ShortcutRecorder::new(
            format!("shortcut-recorder-{action}"),
            &state,
            move |s: &mut State| &mut s.shortcut_recorders.states[index],
        )
        .label(shortcut_name(action))
        .reserved(reserved_for(s, action))
        .reset_to_spec(&design::shortcut_chord_spec(default))
        .clearable(true)
        .on_change(move |s: &mut State, next: Option<&Shortcut>, _: &mut Tx| {
            let spec = next.map(design::orbit_shortcut_string).unwrap_or_default();
            s.data
                .preferences
                .shortcuts
                .insert(change_action.clone(), spec.clone());
            let action_id = change_action.clone();
            s.change(move |core| {
                let mut settings = core.store.preferences()?;
                settings.shortcuts.insert(action_id.clone(), spec.clone());
                core.store.save_preferences(&settings)
            });
            Ok(())
        });
        let recorder = recorder.build(p);
        section = section.row(
            SettingsRow::new(format!("shortcut-{action}"), shortcut_name(action))
                .icon(&rune_kit::glyphs::KEYBOARD)
                .description_or_problem(&state, "Application shortcut")
                .control(recorder)
                .build(p),
        );
    }
    vec![section.build(p)]
}

fn reserved_for(s: &State, current: &str) -> Reserved {
    let mut reserved = Reserved::new()
        .with_spec("mod+space", "Spotlight")
        .with_spec("mod+q", "Quit Orbit")
        .with_spec("mod+h", "Hide Orbit")
        .with_spec("mod+m", "Minimize")
        .with_spec("mod+shift+3", "macOS screenshots")
        .with_spec("mod+shift+4", "macOS screenshots")
        .with_spec("mod+shift+5", "macOS screenshots");
    for (index, (other, default)) in crate::domain::SHORTCUTS.iter().enumerate() {
        if *other == current {
            continue;
        }
        let shortcut = s.shortcut_recorders.states[index]
            .shortcut()
            .cloned()
            .or_else(|| {
                s.data
                    .preferences
                    .shortcuts
                    .get(*other)
                    .and_then(|spec| design::parse_shortcut(spec))
                    .or_else(|| design::parse_shortcut(default))
            });
        if let Some(shortcut) = shortcut {
            reserved = reserved.with(shortcut, shortcut_name(other));
        }
    }
    reserved
}

fn history(s: &State, p: Paint) -> Vec<El> {
    let resume = s.data.preferences.resume_sessions_on_launch;
    let section = SettingsSection::new("local-history", "Session continuity")
        .caption("Terminal output and session records stay private on this Mac.")
        .row(
            SettingsRow::new("continue-sessions", "Continue sessions after relaunch")
                .icon(&icons::ARCHIVE)
                .description("Resume running agents with their exact native session and reopen shells in their last folder with saved scrollback.")
                .switch(resume, |s: &mut State, on: bool| {
                    s.data.preferences.resume_sessions_on_launch = on;
                    s.preferences(move |prefs| prefs.resume_sessions_on_launch = on);
                })
                .build(p),
        )
        .row(
            SettingsRow::new("clear-scrollback", "Exited session scrollback")
                .icon(&icons::TRASH)
                .description("Delete stored output for exited sessions in the local Orbit SQLite database.")
                .control(
                    Button::new("Clear…")
                        .tone(ButtonTone::Danger)
                        .size(ButtonSize::Regular)
                        .on_press(|s: &mut State| {
                            s.dialog = Some(Dialog::new(Form::ClearScrollback, &[]))
                        })
                        .build(p),
                )
                .build(p),
        )
        .build(p);
    vec![section]
}

fn permissions(s: &State, p: Paint) -> Vec<El> {
    let permission_value = s.notification_permission;
    let granted = permission_value.is_some_and(|permission| permission.is_allowed());
    let status = if granted {
        PermissionStatus::Granted
    } else {
        PermissionStatus::Required
    };
    let (purpose, action_label, purpose_tone) = if granted {
        (
            "Orbit can notify you when an agent finishes or needs attention.",
            None,
            Tone::Muted,
        )
    } else {
        match permission_value {
            Some(rune_notify::Permission::NotDetermined) | None => (
                "Notify when an agent finishes, needs attention, or reports an error.",
                Some("Allow…"),
                Tone::Muted,
            ),
            Some(rune_notify::Permission::Denied) => (
                "Notifications are off for Orbit. Turn them on in System Settings.",
                Some("Open Settings"),
                Tone::Warning,
            ),
            Some(rune_notify::Permission::Unavailable) => (
                "Notifications become available when Orbit runs as the signed Orbit.app bundle.",
                Some("Open Settings"),
                Tone::Muted,
            ),
            _ => (
                "Notification permission state is unavailable.",
                None,
                Tone::Muted,
            ),
        }
    };
    let mut row_builder = PermissionRow::new(
        "notification-permission",
        &icons::NOTIFICATIONS,
        "Notifications",
        purpose,
        status,
    )
    .purpose_tone(purpose_tone)
    .primary(false);
    if let Some(label) = action_label {
        row_builder =
            row_builder
                .action_label(label)
                .on_action(move |s: &mut State, tx: &mut Tx| {
                    match permission_value {
                        Some(
                            rune_notify::Permission::Denied | rune_notify::Permission::Unavailable,
                        ) => {
                            if let Err(error) = rune_notify::open_settings() {
                                s.notice =
                                    Some(format!("Could not open notification settings: {error}"));
                            }
                        }
                        _ => {
                            s.request_notification_permission();
                            s.notice = Some("Requested notification permission from macOS.".into());
                        }
                    }
                    let _ = tx;
                });
    }
    let refresh = Button::new("Refresh")
        .tone(ButtonTone::GhostMuted)
        .size(ButtonSize::Regular)
        .on_press(|s: &mut State, _: &mut Tx| s.refresh_notification_permission())
        .build(p);
    let checklist = PermissionChecklist::new("orbit-permissions", "Privacy permissions")
        .accessory(refresh)
        .row(row_builder)
        .build(p);
    let policy = anomaly_rune_ui::Callout::info(
        "notification-privacy",
        "Local-first by default",
    )
    .description("Prompts, source code, and terminal output never leave this Mac. Notifications only show the session title and what the agent reported.")
    .build(p);
    vec![checklist, policy]
}

fn about(s: &State, p: Paint) -> Vec<El> {
    let native_details = SettingsSection::new("native-runtime", "Native runtime")
        .row(
            SettingsRow::new("runtime", "Execution runtime")
                .icon(&icons::TERMINAL)
                .description("Rust and Rune · local SQLite · system PTYs")
                .build(p),
        )
        .row(
            SettingsRow::new("privacy", "Data boundary")
                .icon(&icons::SHIELD)
                .description("Projects, sessions, prompts, and terminal history stay local.")
                .build(p),
        )
        .build(p);
    let pane = AboutPane::new("Orbit", env!("CARGO_PKG_VERSION"))
        .tagline("Terminal-first developer workspace")
        .build_id("native ADE · Rune")
        .channel(Channel::Beta)
        .mark(design::brand_logo(p, 64.0))
        .extra(native_details)
        .copyright("RAXZA Orbit · Apple Silicon native ADE")
        .build(p);
    let _ = s;
    vec![pane]
}

pub(in crate::ui) fn control(s: &State, p: Paint) -> El {
    let projects: Vec<_> = s
        .data
        .projects
        .iter()
        .filter(|project| !project.archived)
        .collect();
    if projects.is_empty() {
        return scroll(
            "control-center",
            EmptyState::new("control-empty", &icons::FOLDER, "No active projects yet")
                .description("Open a project folder to see local progress and readiness here.")
                .action(
                    Button::new("Open Folder…")
                        .tone(ButtonTone::Primary)
                        .on_press(super::dialogs::open_folder)
                        .build(p),
                )
                .build(p),
        );
    }
    let mut section = SettingsSection::new("local-projects", "Local projects")
        .caption("Metadata stays local until central control plane sync is enabled.");
    for project in projects {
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
        let mut controls = row().center_y().gap(8.0);
        if total > 0 {
            controls = controls.child(
                Progress::new(Some(completed as f32 / total as f32))
                    .build(p.k)
                    .label(format!("{} task progress", project.name))
                    .w(120.0),
            );
        }
        controls = controls.child(
            Button::new("Open tasks")
                .tone(ButtonTone::Neutral)
                .size(ButtonSize::Regular)
                .on_press(move |s: &mut State| {
                    s.set_view(View::Tasks);
                    s.select(Scope {
                        project: id.clone(),
                        worktree: None,
                    });
                })
                .build(p),
        );
        section = section.row(
            SettingsRow::new(format!("project-{}", project.id), project.name.clone())
                .icon(&icons::FOLDER)
                .description(summary)
                .control(controls)
                .build(p),
        );
    }
    scroll(
        "control-center",
        col()
            .w_full()
            .max_w(p.m.content_max + 2.0 * p.m.card_edge())
            .self_center()
            .px(p.m.card_edge())
            .py(p.m.gutter)
            .child(section.build(p)),
    )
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

#[cfg(all(test, feature = "diagnostics"))]
mod tests {
    use super::*;
    use rune::{Env, Runtime};

    fn has_key(rt: &Runtime<State>, key: &str) -> bool {
        rt.elements()
            .iter()
            .any(|item| !item.exiting && item.key.as_deref() == Some(key))
    }

    fn click(rt: &mut Runtime<State>, key: &str) {
        let item = rt
            .elements()
            .into_iter()
            .find(|item| !item.exiting && item.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("Missing element {key}"));
        let (x, y) = (
            item.rect[0] + item.rect[2] / 2.0,
            item.rect[1] + item.rect[3] / 2.0,
        );
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
    }

    #[test]
    fn settings_shell_renders_every_pane_and_returns_to_workspace() {
        let mut state = State {
            view: View::Settings,
            previous_view: View::Tasks,
            ..State::default()
        };
        state.sync_shortcut_recorders();
        let mut rt = Runtime::new(state, crate::ui::view, (1040.0, 760.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(has_key(&rt, "window"));
        let page_rect = rt
            .elements()
            .into_iter()
            .find(|item| item.key.as_deref() == Some("settings-page"))
            .expect("settings page")
            .rect;
        assert!(
            page_rect[3] > 100.0,
            "settings page collapsed: {page_rect:?}"
        );
        assert!(has_key(&rt, "settings-back"));
        assert!(has_key(&rt, "settings-nav-appearance"));
        assert!(has_key(&rt, "theme-switch-0"));
        for pane in SettingsPane::ALL {
            click(&mut rt, &format!("settings-nav-{}", pane.key()));
            assert_eq!(rt.state.settings_pane, pane);
            rt.frame(0.0);
            match pane {
                SettingsPane::Appearance => assert!(has_key(&rt, "terminal-preview")),
                SettingsPane::Executables => {
                    assert!(has_key(&rt, "agent-codex"));
                    assert!(has_key(&rt, "chat-agent-codex"));
                    assert!(has_key(&rt, "chat-executables"));
                }
                SettingsPane::QuickCommands => assert!(has_key(&rt, "add-quick-command")),
                SettingsPane::Shortcuts => assert!(has_key(&rt, "shortcut-splitRight")),
                SettingsPane::History => assert!(has_key(&rt, "continue-sessions")),
                SettingsPane::Permissions => assert!(has_key(&rt, "notification-permission")),
                SettingsPane::About => assert!(has_key(&rt, "about")),
            }
        }
        click(&mut rt, "settings-back");
        assert_eq!(rt.state.view, View::Tasks);
    }
}
