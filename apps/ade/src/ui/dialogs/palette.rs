use super::*;
use design::{icons, keycaps, mark, provider_glyph, search_field};
use rune_kit::{KeybindVariant, shell::SidebarRow};

#[derive(Clone)]
enum Action {
    Launch(&'static str, bool),
    Command(String),
    OpenProject,
    Worktree,
    Settings,
}

struct Entry {
    key: String,
    label: String,
    detail: Option<&'static str>,
    shortcut: Option<String>,
    glyph: &'static rune::Icon,
    action: Action,
}

fn shortcut_for(s: &State, action_key: &str) -> Option<String> {
    s.data
        .preferences
        .shortcuts
        .get(action_key)
        .filter(|value| !value.is_empty())
        .cloned()
}

fn entries(s: &State, query: &str) -> Vec<Entry> {
    let mut entries = Vec::new();
    for (preset, name) in PRESETS {
        entries.push(Entry {
            key: format!("launch-{preset}"),
            label: if preset == "custom" {
                "Run a command…".into()
            } else {
                format!("Run {name}")
            },
            detail: s
                .data
                .providers
                .get(preset)
                .is_some_and(Option::is_none)
                .then_some("Configure executable"),
            shortcut: (preset == "shell")
                .then(|| shortcut_for(s, "newSession"))
                .flatten(),
            glyph: if preset == "custom" {
                &icons::CODE
            } else {
                provider_glyph(preset)
            },
            action: Action::Launch(preset, false),
        });
        if matches!(preset, "codex" | "claude") {
            entries.push(Entry {
                key: format!("resume-{preset}"),
                label: format!("{name} resume picker"),
                detail: None,
                shortcut: None,
                glyph: &icons::RESET,
                action: Action::Launch(preset, true),
            });
        }
    }
    entries.extend(
        s.data
            .commands
            .iter()
            .filter(|command| {
                command.project_id.as_ref().is_none_or(|project| {
                    s.scope
                        .as_ref()
                        .is_some_and(|scope| &scope.project == project)
                })
            })
            .map(|command| Entry {
                key: format!("quick-{}", command.id),
                label: command.label.clone(),
                detail: Some("Quick command"),
                shortcut: None,
                glyph: &icons::CODE,
                action: Action::Command(command.command.clone()),
            }),
    );
    entries.extend([
        Entry {
            key: "palette-open-project".into(),
            label: "Open project folder…".into(),
            detail: None,
            shortcut: None,
            glyph: &icons::FOLDER,
            action: Action::OpenProject,
        },
        Entry {
            key: "palette-settings".into(),
            label: "Settings".into(),
            detail: None,
            shortcut: shortcut_for(s, "settings"),
            glyph: &icons::SETTINGS_GEAR,
            action: Action::Settings,
        },
    ]);
    if s.scope.is_some() {
        entries.push(Entry {
            key: "palette-new-worktree".into(),
            label: "New worktree…".into(),
            detail: None,
            shortcut: None,
            glyph: &icons::BRANCH,
            action: Action::Worktree,
        });
    }
    let query = query.trim().to_lowercase();
    entries.retain(|entry| {
        let label = entry.label.to_lowercase();
        query.split_whitespace().all(|word| label.contains(word))
    });
    entries
}

fn activate(s: &mut State, action: Action, tx: &mut Tx) {
    match action {
        Action::Launch("custom", _) => s.dialog = Some(Dialog::new(Form::Custom, &[""])),
        Action::Launch(preset, picker) => s.launch(Launch {
            preset: preset.into(),
            picker,
            ..Launch::default()
        }),
        Action::Command(command) => s.launch(Launch {
            preset: "custom".into(),
            custom: Some(command),
            ..Launch::default()
        }),
        Action::Worktree => s.dialog = Some(Dialog::new(Form::Worktree, &["", "HEAD"])),
        Action::Settings => s.set_view(View::Settings),
        Action::OpenProject => {
            s.dialog = None;
            open_folder(s, tx);
        }
    }
}

pub(in crate::ui) fn key(s: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    if !matches!(event.key, Key::Up | Key::Down | Key::Enter)
        || event.mods.cmd
        || event.mods.ctrl
        || event.mods.alt
    {
        return false;
    }
    let Some(dialog) = s
        .dialog
        .as_ref()
        .filter(|d| matches!(d.form, Form::Palette))
    else {
        return false;
    };
    let entries = entries(s, &dialog.fields[0].text);
    if entries.is_empty() {
        return true;
    }
    let current = dialog.selected.min(entries.len() - 1);
    let next = match event.key {
        Key::Up => (current + entries.len() - 1) % entries.len(),
        Key::Down => (current + 1) % entries.len(),
        Key::Enter => {
            activate(s, entries[current].action.clone(), tx);
            return true;
        }
        _ => unreachable!(),
    };
    if let Some(dialog) = &mut s.dialog {
        dialog.selected = next;
    }
    tx.scroll_into_view(&entries[next].key);
    true
}

pub(super) fn view(s: &State, d: &Dialog, p: &Palette, k: &Kit) -> El {
    let options = entries(s, &d.fields[0].text);
    let selected = d.selected.min(options.len().saturating_sub(1));
    let mut list = col().gap(2.0).w_full().padding(3.0);
    if options.is_empty() {
        list = list.child(label("No matching commands", 12.0, 460.0, p.quiet).padding(12.0));
    }
    for (index, option) in options.into_iter().enumerate() {
        let mut item = SidebarRow::new(option.label)
            .avatar(mark(
                option.glyph,
                if index == selected { p.accent } else { p.quiet },
            ))
            .height(34.0)
            .selected(index == selected)
            .select_only()
            .on_select(move |s: &mut State, tx| activate(s, option.action.clone(), tx));
        if let Some(detail) = option.detail {
            item = item.detail(detail);
        }
        if let Some(shortcut) = option.shortcut {
            item = item.trailing(keycaps(k, &shortcut, KeybindVariant::Ghost));
        }
        list = list.child(item.build(k).key(option.key));
    }
    col()
        .key("command-search-panel")
        .w_full()
        .gap(8.0)
        .min_h(0.0)
        .child(
            search_field(k, "Find a command…", &d.fields[0], |s| {
                &mut s.dialog.as_mut().unwrap().fields[0]
            })
            .key("palette-search")
            .on_mount_any(|tx| tx.focus("palette-search", false)),
        )
        .child(
            col()
                .key("command-results")
                .min_h(52.0)
                .max_h(340.0)
                .w_full()
                .scroll(rune::ScrollSpec::default())
                .scroll_edge_fade(7.0)
                .child(list),
        )
        .child(
            row()
                .w_full()
                .pt(8.0)
                .border_sides([1.0, 0.0, 0.0, 0.0], p.rule_subtle)
                .center_y()
                .gap(12.0)
                .child(hint(k, p, "ArrowUp+ArrowDown", "Navigate"))
                .child(hint(k, p, "Enter", "Run"))
                .child(hint(k, p, "Escape", "Close")),
        )
}

fn hint(k: &Kit, p: &Palette, keys: &str, name: &str) -> El {
    row()
        .center_y()
        .gap(5.0)
        .child(keycaps(k, keys, KeybindVariant::Ghost))
        .child(label(name, 11.0, 460.0, p.faint))
}
