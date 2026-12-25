mod sessions;

use super::*;
use crate::domain::Project;
use anomaly_rune_ui::NavItem;
use design::{icons, small_action};
use rune::{PopupItem, PopupMenu};
use rune_kit::Collapsible;
use rune_kit::shell::{Sidebar, SidebarRow};

pub(super) use sessions::session_row;
use sessions::sessions_list;

const SECTIONS: [(View, &str, &rune::Icon); 4] = [
    (View::Terminal, "Terminal", &icons::TERMINAL),
    (View::Chat, "Chat", &icons::SPEECH_BUBBLE),
    (View::Tasks, "Tasks", &icons::CHECKLIST),
    (View::Control, "Control Center", &icons::STATUS),
];
const BADGE_PALETTE: [u32; 6] = [0x3b6ea5, 0x7c5295, 0x2e7d6b, 0xa86432, 0x5c6bc0, 0x8f4f63];

pub(in crate::ui) fn sidebar(s: &State, p: Paint, layer: &mut Vec<El>) -> El {
    let mut navigation = Vec::new();
    for (view, name, icon) in SECTIONS {
        navigation.push(
            NavItem::new(format!("nav-{view:?}"), icon, name)
                .selected(s.view == view)
                .on_press(move |s: &mut State| s.set_view(view))
                .build(p),
        );
    }
    navigation.push(
        NavItem::new("nav-new-session", &icons::PLUS, "New session")
            .on_press(|s: &mut State| s.open_new_session())
            .build(p),
    );
    let body = col()
        .key("orbit-sidebar-body")
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .gap(0.0)
        .pt(4.0)
        .pb(6.0)
        .children(navigation)
        .child(scroll("sessions-scroll", sessions_list(s, p, layer)).pt(12.0));

    let footer = row()
        .key("orbit-sidebar-footer")
        .w_full()
        .center_y()
        .gap(4.0)
        .px(6.0)
        .py(4.0)
        .child(
            small_action(p, &icons::SETTINGS_GEAR, "Settings (⌘,)", |s, _| {
                s.set_view(View::Settings)
            })
            .key("settings"),
        )
        .child(el().grow(1.0))
        .child(
            design::icon_control(&icons::ARCHIVE, "Archived sessions")
                .pressed(s.show_archived_sessions)
                .on_press(|s: &mut State| s.show_archived_sessions = !s.show_archived_sessions)
                .build(p.k)
                .key("session-history"),
        );

    Sidebar::new()
        .label("Orbit navigation")
        .inset(0.0)
        .body(body)
        .footer(footer)
        .build(p.k)
        .key("sidebar-content")
        .w_full()
        .h_full()
}

fn project_group(s: &State, project: &Project, rows: Vec<El>, p: Paint, layer: &mut Vec<El>) -> El {
    let id = project.id.clone();
    let context = project.clone();
    let expanded = s
        .data
        .preferences
        .sidebar_expanded_projects
        .get(&id)
        .copied()
        .unwrap_or(true);
    let current = s
        .scope
        .as_ref()
        .is_some_and(|scope| scope.project == project.id);
    let name = project.name.clone();
    let ink = if current {
        p.k.c.text_strong
    } else {
        p.muted()
    };
    let avatar = project_avatar(s, project, p);
    let chevron = if expanded {
        &icons::CHEVRON_DOWN
    } else {
        &icons::CHEVRON_RIGHT
    };
    let chevron_ink = p.faint();
    let menu_project = project.clone();
    let menu_anchor = format!("project-actions-{}", project.id);
    let menu_key = menu_anchor.clone();
    let menu_action = design::icon_control(&icons::OUTLINE_DOTS, "Project actions")
        .variant(rune_kit::IconButtonVariant::Ghost)
        .side(24.0)
        .on_press(move |_: &mut State, tx: &mut Tx| {
            project_menu(&menu_project, menu_key.as_str(), tx)
        })
        .build(p.k)
        .key(menu_anchor)
        .group_opacity(0.0, 1.0);
    let plus_anchor = format!("project-new-session-{}", project.id);
    let plus_button = design::icon_control(&icons::PLUS, "New session in project")
        .variant(rune_kit::IconButtonVariant::Ghost)
        .side(24.0)
        .build(p.k)
        .key(plus_anchor.clone());
    let plus = launch_menu::quick_launch_trigger(
        s,
        Some(project.id.clone()),
        p,
        &plus_anchor,
        plus_button,
        layer,
    )
    .group_opacity(0.0, 1.0);
    let actions = row().center_y().gap(2.0).child(menu_action).child(plus);
    let mut group = Collapsible::new(project.name.clone(), expanded)
        .key(format!("project-group-{}", project.id))
        .arrow_end()
        .arrow_color(Color::TRANSPARENT)
        .trailing(actions)
        .title_with(move |font, _| {
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(avatar)
                .child(
                    text(name)
                        .font(font)
                        .color(ink)
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(design::mark(chevron, chevron_ink).group_opacity(0.0, 1.0))
        })
        .on_toggle_tx(move |s: &mut State, _| {
            let expanded = {
                let expanded = s
                    .data
                    .preferences
                    .sidebar_expanded_projects
                    .entry(id.clone())
                    .or_insert(true);
                *expanded = !*expanded;
                *expanded
            };
            let id = id.clone();
            s.preferences(move |prefs| {
                prefs.sidebar_expanded_projects.insert(id, expanded);
            });
        });
    for child in rows {
        group = group.child(child);
    }
    group
        .build(p.k)
        .px(8.0)
        .hover_group()
        .on_secondary_press(move |_: &mut State, point, tx| project_menu(&context, point, tx))
}

pub(in crate::ui) fn project_avatar(s: &State, project: &Project, p: Paint) -> El {
    let initials = project_monogram(&project.name);
    let appearance = project.appearance.as_ref();
    let value = appearance
        .and_then(|data| data["value"].as_str())
        .unwrap_or("");
    let index = project
        .name
        .bytes()
        .fold(0usize, |sum, byte| sum.wrapping_add(byte as usize))
        % BADGE_PALETTE.len();
    let fallback = || match appearance.and_then(|data| data["kind"].as_str()) {
        Some("emoji") if !value.is_empty() => label(value, 12.0, 500.0, p.k.c.text_strong)
            .w(18.0)
            .center(),
        Some("github") => design::mark(&icons::GITHUB, p.k.c.text_strong),
        Some("icon") => design::mark(
            match value {
                "code" => &icons::CODE,
                "terminal" => &icons::TERMINAL,
                "branch" => &icons::BRANCH,
                "globe" => &icons::GLOBE,
                "rocket" => &icons::WORKSPACE_NEW,
                "box" => &icons::CUBE,
                _ => &icons::FOLDER,
            },
            p.k.c.text_strong,
        ),
        _ => el()
            .size(18.0, 18.0)
            .radius(p.m.radii.sm)
            .fill(Color::srgb(BADGE_PALETTE[index]))
            .center()
            .child(label(
                if value.is_empty() {
                    initials
                } else {
                    value.to_string()
                },
                8.5,
                700.0,
                Color::WHITE,
            )),
    };
    let avatar = appearance.and_then(|data| {
        (data["kind"] == "github")
            .then(|| s.avatars.get(value))
            .flatten()
    });
    match avatar {
        Some(super::super::avatar::Avatar::Ready(image)) if !image.is_not_found() => el()
            .size(18.0, 18.0)
            .radius(p.m.radii.sm)
            .pixels_fit(image.pixels(), rune::SurfaceFit::Fill),
        Some(super::super::avatar::Avatar::Unavailable(message)) => {
            fallback().help(message.clone())
        }
        _ => fallback(),
    }
}

fn project_monogram(name: &str) -> String {
    let letters: String = name
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .take(2)
        .map(|ch| ch.to_ascii_uppercase())
        .collect();
    if letters.is_empty() {
        "PR".into()
    } else {
        letters
    }
}

fn project_menu(project: &Project, anchor: impl Into<rune::PopupAnchor>, tx: &mut Tx) {
    let project = project.clone();
    tx.popup_menu(
        PopupMenu::picker(
            [
                ("rename", "Rename project"),
                ("appearance", "Project appearance"),
                ("workspace", "Open workspace"),
                ("open", "Reveal in Finder"),
                (
                    "pin",
                    if project.pinned {
                        "Unpin project"
                    } else {
                        "Pin project"
                    },
                ),
                ("up", "Move project up"),
                ("down", "Move project down"),
                ("remove", "Remove project…"),
                (
                    "archive",
                    if project.archived {
                        "Restore"
                    } else {
                        "Archive"
                    },
                ),
            ],
            "",
        ),
        anchor,
        move |s: &mut State, picked, tx| match picked {
            Some("rename") => {
                s.dialog = Some(Dialog::new(
                    Form::ProjectName(project.id.clone()),
                    &[&project.name],
                ))
            }
            Some("appearance") => {
                let settings = project.appearance.as_ref();
                let get = |key: &str| settings.and_then(|value| value[key].as_str()).unwrap_or("");
                s.dialog = Some(Dialog::new(
                    Form::Appearance(project.id.clone()),
                    &[get("kind"), get("value")],
                ));
            }
            Some("workspace") => {
                s.set_view(View::Terminal);
                s.select(Scope {
                    project: project.id.clone(),
                    worktree: None,
                });
            }
            Some("pin") => {
                let id = project.id.clone();
                s.change(move |core| core.store.pin_project(&id, !project.pinned));
            }
            Some("up" | "down") => {
                let id = project.id.clone();
                let offset = if picked == Some("up") { -1 } else { 1 };
                s.change(move |core| core.store.reorder_project(&id, offset));
            }
            Some("open") => {
                if let Err(error) = tx.reveal_path(&project.path) {
                    s.notice = Some(error.to_string());
                }
            }
            Some("remove") => {
                s.dialog = Some(Dialog::new(Form::RemoveProject(project.id.clone()), &[]))
            }
            Some("archive") => {
                let id = project.id.clone();
                s.change(move |core| core.store.archive_project(&id, !project.archived));
            }
            _ => {}
        },
    );
}

#[cfg(all(test, feature = "diagnostics"))]
mod tests {
    use super::*;
    use rune::{Env, PopupEntry, Runtime};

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
            .unwrap_or_else(|| {
                panic!(
                    "Missing element {key}; present: {:?}",
                    rt.elements()
                        .iter()
                        .filter_map(|item| item.key.as_deref())
                        .collect::<Vec<_>>()
                )
            });
        let (x, y) = (
            item.rect[0] + item.rect[2] / 2.0,
            item.rect[1] + item.rect[3] / 2.0,
        );
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.0);
    }

    fn width(rt: &Runtime<State>, key: &str) -> f32 {
        rt.elements()
            .into_iter()
            .find(|item| item.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("Missing pane {key}"))
            .rect[2]
    }

    #[test]
    fn sidebar_navigation_and_secondary_menu_work_at_both_widths() -> Result<()> {
        let root = tempfile::tempdir()?;
        let store = crate::store::Store::open(root.path())?;
        let project = store.add_project(root.path())?;
        for (id, title, preset) in [
            ("shell", "Plain shell", "shell"),
            ("agent", "Fix sidebar", "codex"),
        ] {
            store.db.execute(
                "INSERT INTO terminal_sessions (id, project_id, title, preset, cwd, status,
                 created_at, updated_at) VALUES (?1,?2,?3,?4,?5,?6,'test','test')",
                rusqlite::params![
                    id,
                    project,
                    title,
                    preset,
                    root.path().to_str().unwrap(),
                    if id == "agent" { "running" } else { "exited" }
                ],
            )?;
        }
        store
            .db
            .execute("UPDATE terminal_sessions SET pinned=1 WHERE id='agent'", [])?;

        for (size, theme, grouped) in [
            ((1310.0, 820.0), "dark", false),
            ((620.0, 480.0), "light", true),
        ] {
            let preferences = Preferences {
                theme: theme.into(),
                sidebar_group_by_project: grouped,
                ..Preferences::default()
            };
            let state = State {
                data: Data {
                    projects: store.projects()?,
                    sessions: store.sessions()?,
                    preferences,
                    ..Data::default()
                },
                ..State::default()
            };
            let mut rt = Runtime::new(state, crate::ui::view, size, Env::new(theme == "dark", 1.0));
            rt.frame(0.0);
            assert!(
                has_key(&rt, "session-pin-agent"),
                "initial keys: {:?}",
                rt.elements()
                    .iter()
                    .filter_map(|item| item.key.as_deref())
                    .collect::<Vec<_>>()
            );
            assert!(has_key(&rt, "sidebar-command-palette"));
            assert!(has_key(&rt, "sidebar-toggle"));
            assert!(!has_key(&rt, "nav-projects"));

            click(&mut rt, "session-list-trigger");
            assert!(rt.state.data.preferences.sidebar_sessions_collapsed);
            for _ in 0..30 {
                rt.frame(1.0 / 60.0);
            }
            assert!(!has_key(&rt, "session-agent"));
            click(&mut rt, "session-list-trigger");
            for _ in 0..30 {
                rt.frame(1.0 / 60.0);
            }
            assert!(!rt.state.data.preferences.sidebar_sessions_collapsed);
            assert!(has_key(&rt, "session-agent"));

            if grouped {
                let group_key = format!("project-group-{project}");
                let trigger_key = format!("{group_key}-trigger");
                assert!(has_key(&rt, &group_key));
                click(&mut rt, &trigger_key);
                assert_eq!(
                    rt.state
                        .data
                        .preferences
                        .sidebar_expanded_projects
                        .get(&project),
                    Some(&false)
                );
                click(&mut rt, &trigger_key);
                assert_eq!(
                    rt.state
                        .data
                        .preferences
                        .sidebar_expanded_projects
                        .get(&project),
                    Some(&true)
                );
            }

            let session_row = rt
                .elements()
                .into_iter()
                .find(|item| !item.exiting && item.key.as_deref() == Some("session-agent"))
                .expect("agent session row");
            let (x, y) = (
                session_row.rect[0] + session_row.rect[2] / 2.0,
                session_row.rect[1] + session_row.rect[3] / 2.0,
            );
            rt.secondary_down(x, y);
            rt.secondary_up(x, y);
            rt.frame(0.0);
            let menu = rt
                .popup_menu()
                .expect("secondary click opens the agent menu");
            for action in ["rename", "pin", "unread", "archive", "delete"] {
                assert!(
                    menu.entries()
                        .iter()
                        .any(|item| matches!(item, PopupEntry::Item(item) if item.id() == action))
                );
            }
            rt.resolve_popup(Some("rename"))?;
            rt.frame(0.0);
            assert!(has_key(&rt, "dialog-field-0"));
            click(&mut rt, "dialog-cancel");
            assert!(!has_key(&rt, "dialog-field-0"));

            click(&mut rt, "nav-Tasks");
            assert_eq!(rt.state.view, View::Tasks);
            click(&mut rt, "nav-new-session");
            assert!(has_key(&rt, "new-session-dialog"));
            click(&mut rt, "dialog-cancel");
            assert!(!has_key(&rt, "new-session-dialog"));

            click(&mut rt, "sidebar-command-palette");
            assert!(has_key(&rt, "palette-search"));
        }
        store.shutdown()
    }

    #[test]
    fn rune_split_sidebar_close_and_git_inspector_open_animate() {
        let state = State {
            sidebar_pane: rune_kit::shell::PaneState::new(288.0).range(220.0, 410.0),
            git_pane: rune_kit::shell::PaneState::new(crate::ui::INSPECTOR_DEFAULT_WIDTH)
                .range(
                    crate::ui::INSPECTOR_MIN_WIDTH,
                    crate::ui::INSPECTOR_MAX_WIDTH,
                )
                .collapsed(),
            panes_initialized: true,
            ..State::default()
        };
        let mut rt = Runtime::new(state, crate::ui::view, (1310.0, 820.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert_eq!(width(&rt, "orbit-sidebar-pane"), 288.0);
        assert_eq!(width(&rt, "orbit-inspector-pane"), 0.0);
        assert!(has_key(&rt, "sidebar-toggle"));
        assert!(has_key(&rt, "sidebar-workspace-back"));
        assert!(has_key(&rt, "sidebar-workspace-forward"));
        assert!(!has_key(&rt, "new-terminal-tab"));

        click(&mut rt, "sidebar-toggle");
        for _ in 0..40 {
            rt.frame(1.0 / 60.0);
        }
        let sidebar_width = width(&rt, "orbit-sidebar-pane");
        assert!(
            sidebar_width < 288.0,
            "sidebar did not collapse: {sidebar_width}"
        );

        click(&mut rt, "inspector-Git");
        let inspector_width = width(&rt, "orbit-inspector-pane");
        assert!((0.0..=crate::ui::INSPECTOR_DEFAULT_WIDTH).contains(&inspector_width));
        for _ in 0..30 {
            rt.frame(1.0 / 60.0);
        }
        assert!(width(&rt, "orbit-inspector-pane") > 0.0);
    }

    #[test]
    fn sidebar_opens_new_session_and_quick_launch_menus() -> Result<()> {
        let root = tempfile::tempdir()?;
        let store = crate::store::Store::open(root.path())?;
        let project = store.add_project(root.path())?;
        let preferences = Preferences {
            sidebar_group_by_project: true,
            ..Preferences::default()
        };
        let state = State {
            data: Data {
                projects: store.projects()?,
                preferences,
                ..Data::default()
            },
            scope: Some(Scope {
                project: project.clone(),
                worktree: None,
            }),
            ..State::default()
        };
        let mut rt = Runtime::new(state, crate::ui::view, (1310.0, 820.0), Env::new(true, 1.0));
        rt.frame(0.0);

        assert!(!has_key(&rt, "nav-projects"));

        click(&mut rt, "nav-new-session");
        assert!(has_key(&rt, "new-session-dialog"));
        assert!(has_key(&rt, "new-session-open-project"));
        assert!(has_key(&rt, "dialog-field-0"));
        assert!(has_key(&rt, "new-session-project-trigger"));
        assert!(has_key(&rt, "new-session-agent-trigger"));

        click(&mut rt, "new-session-agent-trigger");
        for index in 0..5 {
            assert!(has_key(&rt, &format!("new-session-agent-option-{index}")));
        }
        click(&mut rt, "new-session-agent-option-1");
        assert_eq!(
            dialogs::new_session_draft(&rt.state).map(|draft| draft.preset.as_str()),
            Some("claude")
        );

        click(&mut rt, "new-session-project-trigger");
        assert!(has_key(&rt, "new-session-project-option-0"));
        click(&mut rt, "new-session-project-option-0");
        assert_eq!(
            dialogs::new_session_draft(&rt.state).and_then(|draft| draft.project.as_deref()),
            Some(project.as_str())
        );
        click(&mut rt, "dialog-cancel");
        assert!(rt.state.dialog.is_none());

        let plus_key = format!("project-new-session-{project}");
        click(&mut rt, &plus_key);
        let menu_key = format!("launch-{plus_key}-menu");
        assert!(has_key(&rt, &menu_key));
        let dialog_item = format!("launch-{plus_key}-item-6");
        assert!(has_key(&rt, &dialog_item));
        click(&mut rt, &dialog_item);
        assert!(has_key(&rt, "new-session-dialog"));
        assert_eq!(
            dialogs::new_session_draft(&rt.state).and_then(|draft| draft.project.as_deref()),
            Some(project.as_str())
        );

        store.shutdown()
    }
}
