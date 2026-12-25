use super::*;
use crate::agent;
use anomaly_rune_ui::{Picker, PickerOption, PickerStyle};
use design::{mark, provider_glyph};
use rune_kit::TextInput;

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

pub(super) fn view(s: &State, d: &Dialog, draft: &Draft, p: Paint, layer: &mut Vec<El>) -> El {
    let selected_project = draft.project.as_deref().and_then(|id| {
        s.data
            .projects
            .iter()
            .find(|project| project.id == id && !project.archived)
    });
    let project_options: Vec<PickerOption> = s
        .data
        .projects
        .iter()
        .filter(|project| !project.archived)
        .map(|project| PickerOption::new(project.id.clone(), project.name.clone()))
        .collect();
    let project_field = Picker::new(
        "new-session-project",
        &project_options,
        selected_project.map(|project| project.id.as_str()),
        &s.picker_project,
        |s: &mut State| &mut s.picker_project,
    )
    .style(PickerStyle::Field)
    .label("Project")
    .placeholder("Select a project…")
    .on_choose(|s: &mut State, id, _| set_new_session_project(s, id.to_owned()))
    .build(p, layer);

    let agent_options: Vec<PickerOption> = launch_menu::LAUNCH_PRESETS
        .iter()
        .map(|preset| {
            let mut option =
                PickerOption::new(*preset, agent::label(preset)).icon(provider_glyph(preset));
            if provider_missing(s, preset) {
                option = option.detail("Not installed");
            }
            option
        })
        .collect();
    let agent_field = Picker::new(
        "new-session-agent",
        &agent_options,
        Some(draft.preset.as_str()),
        &s.picker_agent,
        |s: &mut State| &mut s.picker_agent,
    )
    .style(PickerStyle::Field)
    .label("Agent")
    .placeholder("Select an agent…")
    .on_choose(|s: &mut State, id, _| set_new_session_preset(s, id.to_owned()))
    .build(p, layer);

    let name_input = TextInput::new(&d.fields[0])
        .label("Session name")
        .placeholder("Optional session name…")
        .width(None)
        .on_edit(|s: &mut State| &mut s.dialog.as_mut().expect("dialog").fields[0])
        .on_submit(|s: &mut State, _| super::submit(s))
        .build(p.k)
        .key("dialog-field-0")
        .on_mount_any(|tx| tx.focus("dialog-field-0", false));

    col()
        .key("new-session-dialog")
        .w_full()
        .gap(14.0)
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .child(
                            text("Project")
                                .key("project-label")
                                .font(p.label())
                                .color(p.muted())
                                .grow(1.0),
                        )
                        .child(
                            design::icon_control(&design::FOLDER_PLUS, "Open project folder…")
                                .side(22.0)
                                .on_press(|s: &mut State, tx: &mut Tx| {
                                    s.dialog = None;
                                    open_folder(s, tx);
                                })
                                .build(p.k)
                                .key("new-session-open-project"),
                        ),
                )
                .child(project_field),
        )
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(6.0)
                        .child(
                            text("Name")
                                .key("name-label")
                                .font(p.label())
                                .color(p.muted()),
                        )
                        .child(
                            text("Optional")
                                .key("name-optional")
                                .font(p.meta())
                                .color(p.faint()),
                        ),
                )
                .child(name_input),
        )
        .child(
            col()
                .w_full()
                .gap(6.0)
                .child(
                    text("Agent")
                        .key("agent-label")
                        .font(p.label())
                        .color(p.muted()),
                )
                .child(agent_field),
        )
        .child(
            row()
                .key("new-session-hint")
                .w_full()
                .center_y()
                .gap(8.0)
                .child(mark(provider_glyph(&draft.preset), p.k.c.icon_muted))
                .child(
                    text(if provider_missing(s, &draft.preset) {
                        "Install this agent CLI or configure its executable in Settings."
                    } else {
                        "Runs the official CLI in a system PTY inside this project."
                    })
                    .font(p.description())
                    .color(p.muted())
                    .wrap(),
                ),
        )
}

pub(super) fn submit(s: &mut State, draft: &Draft, raw_title: String) {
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
