use super::*;
use crate::agent;
use design::{icon_control, icons, mark, provider_glyph};
use rune_kit::{ControlSize, Select, SelectAppearance, SelectOption, TextInput};

pub(in crate::ui) const DIALOG_WIDTH: f32 = 440.0;
pub(in crate::ui) const SELECT_WIDTH: f32 = DIALOG_WIDTH - 36.0;

#[derive(Clone, Debug)]
pub(in crate::ui) struct Draft {
    pub project: Option<String>,
    pub preset: String,
}

pub(in crate::ui) fn default_project(s: &State) -> Option<String> {
    if let Some(scope) = &s.scope
        && s.data
            .projects
            .iter()
            .any(|project| project.id == scope.project && !project.archived)
    {
        return Some(scope.project.clone());
    }
    s.data
        .projects
        .iter()
        .find(|project| !project.archived)
        .map(|project| project.id.clone())
}

pub(in crate::ui) fn default_preset(s: &State) -> String {
    ["codex", "claude", "antigravity", "opencode"]
        .into_iter()
        .find(|preset| s.data.providers.get(*preset).is_some_and(Option::is_some))
        .unwrap_or("codex")
        .into()
}

pub(in crate::ui) fn provider_missing(s: &State, preset: &str) -> bool {
    agent::is_provider(preset) && s.data.providers.get(preset).is_some_and(Option::is_none)
}

pub(super) fn view(s: &State, d: &Dialog, draft: &Draft, p: &Palette, k: &Kit) -> El {
    let selected_project = draft.project.as_deref().and_then(|id| {
        s.data
            .projects
            .iter()
            .find(|project| project.id == id && !project.archived)
    });
    let project_open = matches!(
        s.launch_menu,
        Some(launch_menu::LaunchMenu::NewSessionProject)
    );
    let agent_open = matches!(
        s.launch_menu,
        Some(launch_menu::LaunchMenu::NewSessionAgent)
    );

    let header = row()
        .w_full()
        .center_y()
        .child(label("New session", 16.5, 650.0, p.ink_bright).grow(1.0))
        .child(
            icon_control(&icons::CLOSE, "Close dialog")
                .side(24.0)
                .on_press(|s: &mut State| {
                    s.launch_menu = None;
                    s.dialog = None;
                })
                .build(k)
                .key("new-session-close"),
        );

    let project_label = row()
        .w_full()
        .center_y()
        .child(label("Project", 12.0, 520.0, p.quiet).grow(1.0))
        .child(
            icon_control(&design::FOLDER_PLUS, "Open project folder…")
                .side(22.0)
                .on_press(|s: &mut State, tx: &mut Tx| {
                    s.launch_menu = None;
                    open_folder(s, tx);
                })
                .build(k)
                .key("new-session-open-project"),
        );

    let project_options: Vec<SelectOption> = s
        .data
        .projects
        .iter()
        .filter(|project| !project.archived)
        .map(|project| SelectOption::new(project.id.clone(), project.name.clone()))
        .collect();
    let project_leading = match selected_project {
        Some(project) => panels::project_avatar(s, project, p),
        None => mark(&icons::FOLDER, p.faint),
    };
    let project_trigger = col().key("new-session-project").w_full().child(
        Select::options("new-session-project", &project_options)
            .current(selected_project.map(|project| project.id.as_str()))
            .placeholder("Select a project…")
            .label("Project")
            .leading(project_leading)
            .appearance(SelectAppearance::Field)
            .control_size(ControlSize::ExtraLarge)
            .fill()
            .open(project_open)
            .on_toggle(|s: &mut State| {
                s.launch_menu = if matches!(
                    s.launch_menu,
                    Some(launch_menu::LaunchMenu::NewSessionProject)
                ) {
                    None
                } else {
                    Some(launch_menu::LaunchMenu::NewSessionProject)
                };
            })
            .build_trigger(k),
    );

    let name_label = row()
        .w_full()
        .center_y()
        .gap(6.0)
        .child(label("Name", 12.0, 520.0, p.quiet))
        .child(label("Optional", 11.5, 440.0, p.faint));

    let name_input = row()
        .w_full()
        .h(38.0)
        .px(10.0)
        .center_y()
        .radius(8.0)
        .fill(p.input_bg)
        .border(1.0, p.rule)
        .child(
            TextInput::new(&d.fields[0])
                .label("Session name")
                .placeholder("Optional session name…")
                .plain()
                .width(None)
                .on_edit(|s: &mut State| &mut s.dialog.as_mut().unwrap().fields[0])
                .on_submit(|s: &mut State, _| super::submit(s))
                .build(k)
                .key("dialog-field-0")
                .grow(1.0)
                .min_w(0.0)
                .on_mount_any(|tx| tx.focus("dialog-field-0", false)),
        );

    let agent_missing = provider_missing(s, &draft.preset).then_some("Not installed");
    let agent_options: Vec<SelectOption> = launch_menu::LAUNCH_PRESETS
        .iter()
        .map(|preset| SelectOption::new(*preset, agent::label(preset)))
        .collect();
    let mut agent_select = Select::options("new-session-agent", &agent_options)
        .current(Some(draft.preset.as_str()))
        .placeholder("Select an agent…")
        .label("Agent")
        .leading(mark(provider_glyph(&draft.preset), p.ink_bright))
        .appearance(SelectAppearance::Field)
        .control_size(ControlSize::ExtraLarge)
        .fill()
        .open(agent_open)
        .on_toggle(|s: &mut State| {
            s.launch_menu = if matches!(
                s.launch_menu,
                Some(launch_menu::LaunchMenu::NewSessionAgent)
            ) {
                None
            } else {
                Some(launch_menu::LaunchMenu::NewSessionAgent)
            };
        });
    if let Some(hint) = agent_missing {
        agent_select = agent_select.trailing(label(hint, 11.0, 460.0, p.faint));
    }
    let agent_trigger = col()
        .key("new-session-agent")
        .w_full()
        .child(agent_select.build_trigger(k));

    let footer = row()
        .w_full()
        .pt(4.0)
        .gap(8.0)
        .justify_end()
        .center_y()
        .child(
            outline_button(k, "Cancel", |s, _| {
                s.launch_menu = None;
                s.dialog = None;
            })
            .key("dialog-cancel"),
        )
        .child(primary(k, "Start session", |s, _| super::submit(s)).key("dialog-confirm"));

    col()
        .key("new-session-dialog")
        .w_full()
        .gap(16.0)
        .child(header)
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(project_label)
                .child(project_trigger),
        )
        .child(col().w_full().gap(6.0).child(name_label).child(name_input))
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(label("Agent", 12.0, 520.0, p.quiet))
                .child(agent_trigger),
        )
        .child(footer)
}

pub(super) fn submit(s: &mut State, draft: &Draft, raw_title: String) {
    s.launch_menu = None;
    let Some(project_id) = draft
        .project
        .clone()
        .filter(|id| {
            s.data
                .projects
                .iter()
                .any(|project| &project.id == id && !project.archived)
        })
        .or_else(|| default_project(s))
    else {
        s.notice = Some("Open a project folder before starting a session".into());
        return;
    };
    let title = raw_title.trim();
    s.launch_in(
        Scope {
            project: project_id,
            worktree: None,
        },
        Launch {
            preset: draft.preset.clone(),
            title: (!title.is_empty()).then(|| title.to_owned()),
            ..Launch::default()
        },
    );
}
