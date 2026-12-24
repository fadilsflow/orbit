use super::*;
use crate::agent;
use design::{icons, mark, provider_glyph, search_field};
use rune_kit::{ControlSize, ListRow, Placement, PopupItem, PopupList};

pub(super) const LAUNCH_PRESETS: [&str; 5] =
    ["shell", "claude", "codex", "antigravity", "opencode"];

pub(super) enum LaunchMenu {
    QuickLaunch {
        anchor: String,
        project: Option<String>,
        search: Box<TextEdit>,
    },
    NewSessionProject,
    NewSessionAgent,
}

impl LaunchMenu {
    pub(super) fn quick(anchor: impl Into<String>, project: Option<String>) -> Self {
        Self::QuickLaunch {
            anchor: anchor.into(),
            project,
            search: Box::new(TextEdit::new("")),
        }
    }

    pub(super) fn is_quick_at(&self, anchor: &str) -> bool {
        matches!(self, Self::QuickLaunch { anchor: key, .. } if key == anchor)
    }
}

pub(super) fn render(s: &State, p: &Palette, k: &Kit, layer: &mut Vec<El>) {
    let Some(menu) = &s.launch_menu else {
        return;
    };
    match menu {
        LaunchMenu::QuickLaunch {
            anchor,
            project,
            search,
        } => render_quick_launch(s, p, k, anchor, project.clone(), search, layer),
        LaunchMenu::NewSessionProject => render_project_picker(s, p, k, layer),
        LaunchMenu::NewSessionAgent => render_agent_picker(s, p, k, layer),
    }
}

fn render_quick_launch(
    s: &State,
    p: &Palette,
    k: &Kit,
    anchor: &str,
    project: Option<String>,
    search: &TextEdit,
    layer: &mut Vec<El>,
) {
    let query = search.text.trim().to_lowercase();
    let matches_query = |label_text: &str, id: &str| {
        query.is_empty()
            || label_text.to_lowercase().contains(&query)
            || id.to_lowercase().contains(&query)
    };

    let mut items = Vec::new();
    let show_shell = matches_query("Shell", "shell");
    if show_shell {
        items.push(PopupItem::new("shell", "Shell").leading(mark(&icons::TERMINAL, p.ink_bright)));
    }
    let matching_agents: Vec<&str> = ["claude", "codex", "antigravity", "opencode"]
        .into_iter()
        .filter(|id| matches_query(agent::label(id), id))
        .collect();
    if show_shell && !matching_agents.is_empty() {
        items.push(PopupItem::divider("shell-agents"));
    }
    for id in matching_agents {
        let mut item =
            PopupItem::new(id, agent::label(id)).leading(mark(provider_glyph(id), p.ink_bright));
        if dialogs::new_session_provider_missing(s, id) {
            item = item.description("Missing");
        }
        items.push(item);
    }

    let search_row = row().w_full().px(6.0).pt(6.0).pb(5.0).child(
        search_field(k, "Search agents…", search, |s| {
            let Some(LaunchMenu::QuickLaunch { search, .. }) = s.launch_menu.as_mut() else {
                unreachable!()
            };
            search
        })
        .key("launch-menu-search")
        .w_full()
        .on_mount_any(|tx| tx.focus("launch-menu-search", false)),
    );

    let dialog_project = project.clone();
    let dialog_action = col().w_full().padding(4.0).child(
        ListRow::new("New session…")
            .key("launch-option-dialog")
            .control_size(ControlSize::Small)
            .leading(mark(&icons::PLUS, p.quiet))
            .on_press(move |s: &mut State| {
                s.launch_menu = None;
                s.open_new_session_for(dialog_project.clone());
            })
            .build(k),
    );

    let action_project = project;
    PopupList::<State>::new("launch", anchor)
        .open(true)
        .placement(Placement::BottomStart)
        .gutter(6.0)
        .width(236.0)
        .padding(4.0)
        .max_height(260.0)
        .surface_fill(p.elevated)
        .header(search_row)
        .footer(dialog_action)
        .items(items)
        .empty_message("No matching agents")
        .on_choose(move |s: &mut State, id: &str, _tx: &mut Tx| {
            launch_preset(s, action_project.clone(), id);
        })
        .on_close(|s: &mut State| s.launch_menu = None)
        .exclude_anchor_press(true)
        .build(k, layer);
}

fn render_project_picker(s: &State, p: &Palette, k: &Kit, layer: &mut Vec<El>) {
    let selected = dialogs::new_session_draft(s).and_then(|draft| draft.project.clone());
    let mut items = Vec::new();
    for project in s.data.projects.iter().filter(|project| !project.archived) {
        let active = selected.as_deref() == Some(project.id.as_str());
        let mut item = PopupItem::new(project.id.clone(), project.name.clone())
            .leading(panels::project_avatar(s, project, p))
            .selected(active);
        if active {
            item = item.trailing(mark(&icons::CHECK, p.accent));
        }
        items.push(item);
    }
    let add_action = col().w_full().padding(4.0).child(
        ListRow::new("Open project folder…")
            .key("new-session-project-add")
            .control_size(ControlSize::Small)
            .leading(mark(&design::FOLDER_PLUS, p.quiet))
            .on_press(|s: &mut State, tx: &mut Tx| {
                s.launch_menu = None;
                dialogs::open_folder(s, tx);
            })
            .build(k),
    );

    PopupList::<State>::new("new-session-project", "new-session-project")
        .open(true)
        .placement(Placement::BottomStart)
        .gutter(6.0)
        .width(dialogs::new_session_select_width())
        .padding(4.0)
        .max_height(260.0)
        .surface_fill(p.elevated)
        .items(items)
        .footer(add_action)
        .empty_message("No projects yet")
        .on_choose(|s: &mut State, id: &str, _tx: &mut Tx| {
            dialogs::set_new_session_project(s, id.to_owned());
            s.launch_menu = None;
        })
        .on_close(|s: &mut State| s.launch_menu = None)
        .exclude_anchor_press(true)
        .build(k, layer);
}

fn render_agent_picker(s: &State, p: &Palette, k: &Kit, layer: &mut Vec<El>) {
    let selected = dialogs::new_session_draft(s).map(|draft| draft.preset.clone());
    let mut items = Vec::new();
    for preset in LAUNCH_PRESETS {
        let active = selected.as_deref() == Some(preset);
        let mut item = PopupItem::new(preset, agent::label(preset))
            .leading(mark(provider_glyph(preset), p.ink_bright))
            .selected(active);
        if dialogs::new_session_provider_missing(s, preset) {
            item = item.description("Not installed");
        }
        if active {
            item = item.trailing(mark(&icons::CHECK, p.accent));
        }
        items.push(item);
    }

    PopupList::<State>::new("new-session-agent", "new-session-agent")
        .open(true)
        .placement(Placement::BottomStart)
        .gutter(6.0)
        .width(dialogs::new_session_select_width())
        .padding(4.0)
        .max_height(260.0)
        .surface_fill(p.elevated)
        .items(items)
        .on_choose(|s: &mut State, id: &str, _tx: &mut Tx| {
            dialogs::set_new_session_preset(s, id.to_owned());
            s.launch_menu = None;
        })
        .on_close(|s: &mut State| s.launch_menu = None)
        .exclude_anchor_press(true)
        .build(k, layer);
}

fn launch_preset(s: &mut State, project: Option<String>, preset: &str) {
    s.launch_menu = None;
    let options = Launch {
        preset: preset.into(),
        ..Launch::default()
    };
    if let Some(project_id) = project {
        s.launch_in(
            Scope {
                project: project_id,
                worktree: None,
            },
            options,
        );
    } else {
        s.launch(options);
    }
}
