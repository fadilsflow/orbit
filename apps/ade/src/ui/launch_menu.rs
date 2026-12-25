use super::*;
use anomaly_rune_ui::{ActionMenu, MenuEntry, MenuItem};
use rune::{Align, Side};

pub(super) const LAUNCH_PRESETS: [&str; 5] =
    ["shell", "claude", "codex", "antigravity", "opencode"];

fn entries() -> Vec<MenuEntry> {
    let mut entries: Vec<MenuEntry> = Vec::new();
    for preset in LAUNCH_PRESETS {
        let title = crate::agent::label(preset);
        entries.push(
            MenuItem::new(preset, title)
                .icon(design::provider_glyph(preset))
                .into(),
        );
    }
    entries.push(MenuEntry::Separator);
    entries.push(
        MenuItem::new("dialog", "New session…")
            .icon(&design::FOLDER_PLUS)
            .into(),
    );
    entries
}

/// Wires a project's "new session" button to an `ActionMenu`, mounting the open menu on `layer`.
pub(super) fn quick_launch_trigger(
    s: &State,
    project: Option<String>,
    p: Paint,
    trigger_key: &str,
    button: El,
    layer: &mut Vec<El>,
) -> El {
    let menu_key = format!("launch-{trigger_key}");
    let menu_state = s.quick_launch.get(&menu_key).cloned().unwrap_or_default();
    let access_key = menu_key.clone();
    let entries = entries();
    let choose_project = project.clone();
    let menu = ActionMenu::new(&menu_key, &entries, &menu_state, move |s: &mut State| {
        s.quick_launch.entry(access_key.clone()).or_default()
    })
    .label("New session")
    .placement(Side::Bottom, Align::Start)
    .min_width(220.0)
    .on_choose(move |s: &mut State, picked, _tx: &mut Tx| match picked {
        "dialog" => s.open_new_session_for(choose_project.clone()),
        preset => launch_preset(s, choose_project.clone(), preset),
    });
    let button = menu.trigger(button);
    menu.mount(p, trigger_key, layer);
    button
}

fn launch_preset(s: &mut State, project: Option<String>, preset: &str) {
    s.close_menus();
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
