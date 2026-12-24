mod sessions;

use super::*;
use crate::domain::Project;
use design::{divider_h, icon_control, icons, small_action};
use rune::{PopupItem, PopupMenu};
use rune_kit::Collapsible;
use rune_kit::shell::{Sidebar, SidebarRow, SidebarSection};

pub(super) use sessions::session_row;
use sessions::sessions_list;

const SECTIONS: [(View, &str, &rune::Icon); 3] = [
    (View::Terminal, "Terminal", &icons::TERMINAL),
    (View::Tasks, "Tasks", &icons::CHECKLIST),
    (View::Control, "Control Center", &icons::STATUS),
];
const BADGE_PALETTE: [u32; 6] = [0x3b6ea5, 0x7c5295, 0x2e7d6b, 0xa86432, 0x5c6bc0, 0x8f4f63];

pub(in crate::ui) fn sidebar(s: &State, p: &Palette, k: &Kit) -> El {
    let top_header = el()
        .key("sidebar-titlebar")
        .w_full()
        .h(design::CHROME_HEIGHT)
        .fill(p.surface)
        .window_drag();

    let mut body = col()
        .key("orbit-sidebar-body")
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .gap(0.0)
        .px(8.0)
        .pb(6.0)
        .pt(2.0);

    if s.view == View::Settings {
        body = body
            .child(
                nav_row(
                    p,
                    k,
                    "Back to workspace",
                    design::mark(&icons::CHEVRON_LEFT, p.quiet),
                    false,
                    |s, _| s.set_view(s.previous_view),
                )
                .key("settings-back"),
            )
            .child(divider_h(k).key("settings-divider").my(4.0));
        let mut section = SidebarSection::new("Settings").key("settings-nav");
        for (name, icon) in [
            ("Appearance", &icons::APPEARANCE),
            ("Agent executables", &icons::PROVIDERS),
            ("Quick commands", &icons::TERMINAL),
            ("Keyboard shortcuts", &icons::KEYBOARD),
            ("Local history", &icons::ARCHIVE),
        ] {
            let active = s.settings_section == name
                || (name == "Appearance" && s.settings_section.is_empty());
            let mark = design::mark(icon, if active { p.ink_bright } else { p.faint });
            section = section.row(
                nav_row(p, k, name, mark, active, move |s, tx| {
                    s.settings_section = name.into();
                    tx.focus("settings-heading", false);
                })
                .key(format!("settings-nav-{name}")),
            );
        }
        body = body.child(section.build(k));
    } else {
        let mut navigation = col().key("sidebar-navigation").w_full().gap(3.0);
        for (view, name, icon) in SECTIONS {
            let active = s.view == view;
            let mark = design::mark(icon, if active { p.ink_bright } else { p.faint });
            navigation = navigation.child(
                nav_row(p, k, name, mark, active, move |s, _| s.set_view(view))
                    .key(format!("nav-{view:?}")),
            );
        }
        navigation = navigation.child(
            nav_row(
                p,
                k,
                "New session",
                design::mark(&icons::PLUS, p.faint),
                false,
                |s, _| s.open_new_session(),
            )
            .key("nav-new-session"),
        );
        body = body
            .child(navigation)
            .child(scroll("sessions-scroll", sessions_list(s, p, k)).pt(20.0));
    }

    let mut footer = row()
        .key("orbit-sidebar-footer")
        .w_full()
        .h(34.0)
        .center_y()
        .px(8.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], p.rule)
        .child(
            small_action(k, &icons::SETTINGS_GEAR, "Settings (⌘,)", |s, _| {
                s.set_view(View::Settings)
            })
            .key("settings"),
        );

    if s.view != View::Settings {
        footer = footer.child(el().grow(1.0)).child(
            icon_control(&icons::ARCHIVE, "Archived sessions")
                .pressed(s.show_archived_sessions)
                .on_press(|s: &mut State| s.show_archived_sessions = !s.show_archived_sessions)
                .build(k)
                .key("session-history"),
        );
    }

    Sidebar::new()
        .label("Orbit navigation")
        .inset(0.0)
        .header(top_header)
        .body(body)
        .footer(footer)
        .build(k)
        .key("sidebar-content")
        .w_full()
        .h_full()
        .fill(p.surface)
        .border_sides([0.0, 1.0, 0.0, 0.0], p.rule)
}

fn nav_row(
    p: &Palette,
    k: &Kit,
    name: &str,
    leading: El,
    active: bool,
    action: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    let el = SidebarRow::new(name)
        .avatar(leading)
        .height(28.0)
        .title_style(rune::TextStyle::new(
            12.5,
            if active { 560.0 } else { 440.0 },
        ))
        .on_select(action)
        .build(k)
        .min_w(0.0);
    if active { el.fill(p.nav_active) } else { el }
}

fn project_group(s: &State, project: &Project, rows: Vec<El>, p: &Palette, k: &Kit) -> El {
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
    let weight = if current { 620.0 } else { 500.0 };
    let ink = if current { p.ink_bright } else { p.quiet };
    let avatar = project_avatar(s, project, p);
    let chevron = if expanded {
        &icons::CHEVRON_DOWN
    } else {
        &icons::CHEVRON_RIGHT
    };
    let chevron_ink = p.faint;
    let menu_project = project.clone();
    let menu_anchor = format!("project-actions-{}", project.id);
    let menu_key = menu_anchor.clone();
    let menu_action = icon_control(&icons::OUTLINE_DOTS, "Project actions")
        .variant(rune_kit::IconButtonVariant::Ghost)
        .side(24.0)
        .on_press(move |_: &mut State, tx: &mut Tx| {
            project_menu(&menu_project, menu_key.as_str(), tx)
        })
        .build(k)
        .key(menu_anchor)
        .group_opacity(0.0, 1.0);
    let new_project = project.id.clone();
    let plus_anchor = format!("project-new-session-{}", project.id);
    let plus_key = plus_anchor.clone();
    let plus_open = s
        .launch_menu
        .as_ref()
        .is_some_and(|menu| menu.is_quick_at(&plus_anchor));
    let plus = icon_control(&icons::PLUS, "New session in project")
        .variant(rune_kit::IconButtonVariant::Ghost)
        .side(24.0)
        .on_press(move |s: &mut State| {
            s.launch_menu = if s
                .launch_menu
                .as_ref()
                .is_some_and(|menu| menu.is_quick_at(&plus_key))
            {
                None
            } else {
                Some(launch_menu::LaunchMenu::quick(
                    plus_key.clone(),
                    Some(new_project.clone()),
                ))
            };
        })
        .build(k)
        .key(plus_anchor);
    let plus = if plus_open {
        plus
    } else {
        plus.group_opacity(0.0, 1.0)
    };
    let actions = row().center_y().gap(2.0).child(menu_action).child(plus);
    let mut group = Collapsible::new(project.name.clone(), expanded)
        .key(format!("project-group-{}", project.id))
        .arrow_end()
        .arrow_color(Color::TRANSPARENT)
        .trailing(actions)
        .title_with(move |mut font, _| {
            font.weight = weight;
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
        .build(k)
        .px(8.0)
        .hover_group()
        .on_secondary_press(move |_: &mut State, point, tx| project_menu(&context, point, tx))
}

pub(in crate::ui) fn project_avatar(s: &State, project: &Project, p: &Palette) -> El {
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
        Some("emoji") if !value.is_empty() => {
            label(value, 12.0, 500.0, p.ink_bright).w(18.0).center()
        }
        Some("github") => design::mark(&icons::GITHUB, p.ink_bright),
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
            p.ink_bright,
        ),
        _ => el()
            .size(18.0, 18.0)
            .radius(4.0)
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
            .radius(4.0)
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
                rt.elements().iter().any(|item| {
                    !item.exiting && item.key.as_deref() == Some("session-pin-agent")
                })
            );
            let center = |rt: &Runtime<State>, key: &str| {
                let [x, y, w, h] = rt
                    .elements()
                    .into_iter()
                    .find(|item| !item.exiting && item.key.as_deref() == Some(key))
                    .unwrap_or_else(|| panic!("Missing sidebar element {key}"))
                    .rect;
                (x + w / 2.0, y + h / 2.0)
            };
            let click = |rt: &mut Runtime<State>, key: &str| {
                let (x, y) = center(rt, key);
                rt.pointer_down(x, y);
                rt.pointer_up(x, y);
                rt.frame(0.0);
            };
            let rect = |rt: &Runtime<State>, key: &str| {
                rt.elements()
                    .into_iter()
                    .find(|item| item.key.as_deref() == Some(key))
                    .unwrap_or_else(|| panic!("Missing sidebar element {key}"))
                    .rect
            };
            let new_session = rect(&rt, "nav-new-session");
            let section_header = rect(&rt, "session-list-trigger");
            let section_gap = section_header[1] - (new_session[1] + new_session[3]);
            assert!((section_gap - 20.0).abs() < 1.0);
            if !grouped {
                assert_eq!(rect(&rt, "session-agent")[3], 30.0);
                let project_icon = rect(&rt, "session-project-icon-agent");
                let agent_icon = rect(&rt, "session-agent-icon-agent");
                assert_eq!(project_icon[2], 16.0);
                assert_eq!(agent_icon[2], 16.0);
                assert_eq!(agent_icon[0] - project_icon[0], 16.0);
                assert_eq!(
                    rt.elements()
                        .into_iter()
                        .find(|item| item.key.as_deref() == Some("session-icons-agent"))
                        .map(|item| item.rect[2]),
                    Some(34.0)
                );
            }
            let filters = rt
                .elements()
                .into_iter()
                .find(|item| item.key.as_deref() == Some("session-filters"))
                .expect("session filter button");
            assert!(
                filters.effective_fill.is_none()
                    || filters.effective_fill == Some(rune::Color::TRANSPARENT)
            );
            assert!(
                rt.elements()
                    .iter()
                    .all(|item| { item.key.as_deref() != Some("sidebar-nav-divider") })
            );
            assert!(
                rt.elements()
                    .iter()
                    .find(|item| item.key.as_deref() == Some("session-filters"))
                    .is_some_and(|item| item.opacity < 0.1)
            );
            let section_trigger = "session-list-trigger";
            let (header_x, header_y) = center(&rt, section_trigger);
            rt.pointer_move(header_x, header_y);
            rt.frame(0.2);
            assert!(
                rt.elements()
                    .iter()
                    .find(|item| item.key.as_deref() == Some("session-filters"))
                    .is_some_and(|item| item.opacity > 0.9)
            );
            let (outside_x, outside_y) = center(&rt, "nav-Terminal");
            rt.pointer_move(outside_x, outside_y);
            rt.frame(0.2);
            assert!(
                rt.elements()
                    .iter()
                    .find(|item| item.key.as_deref() == Some("session-filters"))
                    .is_some_and(|item| item.opacity < 0.1)
            );
            click(&mut rt, section_trigger);
            assert!(rt.state.data.preferences.sidebar_sessions_collapsed);
            for _ in 0..30 {
                rt.frame(1.0 / 60.0);
            }
            assert!(
                !rt.elements()
                    .iter()
                    .any(|item| { !item.exiting && item.key.as_deref() == Some("session-agent") })
            );
            click(&mut rt, section_trigger);
            for _ in 0..30 {
                rt.frame(1.0 / 60.0);
            }
            assert!(!rt.state.data.preferences.sidebar_sessions_collapsed);
            if grouped {
                let group_key = format!("project-group-{project}");
                let trigger_key = format!("{group_key}-trigger");
                let group_height = |rt: &Runtime<State>| {
                    rt.elements()
                        .into_iter()
                        .find(|item| item.key.as_deref() == Some(group_key.as_str()))
                        .expect("project group")
                };
                let expanded_height = group_height(&rt).rect[3];
                click(&mut rt, &trigger_key);
                rt.frame(1.0 / 60.0);
                let closing = group_height(&rt);
                assert_eq!(
                    rt.state
                        .data
                        .preferences
                        .sidebar_expanded_projects
                        .get(&project),
                    Some(&false)
                );
                assert!(closing.rect[3] < expanded_height && closing.rect[3] > closing.target[3]);
                for _ in 0..30 {
                    rt.frame(1.0 / 60.0);
                }
                click(&mut rt, &trigger_key);
                for _ in 0..30 {
                    rt.frame(1.0 / 60.0);
                }
                assert_eq!(
                    rt.state
                        .data
                        .preferences
                        .sidebar_expanded_projects
                        .get(&project),
                    Some(&true)
                );
            }

            assert!(
                !rt.elements()
                    .iter()
                    .any(|item| item.key.as_deref() == Some("session-shell"))
            );
            let sessions = rt.state.data.sessions.clone();
            rt.state
                .data
                .sessions
                .iter_mut()
                .find(|session| session.id == "agent")
                .unwrap()
                .status = "exited".into();
            rt.invalidate();
            rt.frame(0.0);
            assert!(
                !rt.elements()
                    .iter()
                    .any(|item| !item.exiting && item.key.as_deref() == Some("session-agent"))
            );
            rt.state.data.sessions = sessions;
            rt.invalidate();
            rt.frame(0.0);
            click(&mut rt, "session-agent");
            assert!(rt.popup_menu().is_none());
            let (x, y) = center(&rt, "session-agent");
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
            assert!(
                rt.elements()
                    .iter()
                    .any(|item| item.key.as_deref() == Some("dialog-field-0"))
            );
            click(&mut rt, "dialog-cancel");

            click(&mut rt, "nav-Tasks");
            assert_eq!(rt.state.view, View::Tasks);
            click(&mut rt, "nav-new-session");
            assert!(
                rt.elements()
                    .iter()
                    .any(|item| item.key.as_deref() == Some("new-session-dialog"))
            );
            click(&mut rt, "dialog-cancel");
            click(&mut rt, "sidebar-command-palette");
            assert!(
                rt.elements()
                    .iter()
                    .any(|item| item.key.as_deref() == Some("palette-search"))
            );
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
        let width = |rt: &Runtime<State>, key: &str| {
            rt.elements()
                .into_iter()
                .find(|item| item.key.as_deref() == Some(key))
                .unwrap_or_else(|| panic!("Missing Rune pane {key}"))
                .rect[2]
        };
        let click = |rt: &mut Runtime<State>, key: &str| {
            let item = rt
                .elements()
                .into_iter()
                .find(|item| item.key.as_deref() == Some(key))
                .unwrap_or_else(|| panic!("Missing control {key}"));
            let (x, y) = (
                item.rect[0] + item.rect[2] / 2.0,
                item.rect[1] + item.rect[3] / 2.0,
            );
            rt.pointer_down(x, y);
            rt.pointer_up(x, y);
            rt.frame(1.0 / 60.0);
        };

        let rect = |rt: &Runtime<State>, key: &str| {
            rt.elements()
                .into_iter()
                .find(|item| item.key.as_deref() == Some(key))
                .unwrap_or_else(|| panic!("Missing control {key}"))
                .rect
        };
        let fixed_keys = ["sidebar-toggle", "sidebar-command-palette"];
        let fixed_before: Vec<_> = fixed_keys.iter().map(|key| rect(&rt, key)).collect();
        let back_before = rect(&rt, "sidebar-workspace-back");
        let forward_before = rect(&rt, "sidebar-workspace-forward");
        let sidebar_right = rect(&rt, "orbit-sidebar-pane")[0] + rect(&rt, "orbit-sidebar-pane")[2];
        assert!(forward_before[0] + forward_before[2] <= sidebar_right);
        assert!(back_before[0] > fixed_before[1][0] + fixed_before[1][2]);
        assert!(
            rt.elements()
                .iter()
                .all(|item| item.key.as_deref() != Some("new-terminal-tab"))
        );

        assert_eq!(width(&rt, "orbit-sidebar-pane"), 288.0);
        assert_eq!(width(&rt, "orbit-inspector-pane"), 0.0);

        click(&mut rt, "sidebar-toggle");
        let sidebar_width = width(&rt, "orbit-sidebar-pane");
        assert!(sidebar_width > 0.0 && sidebar_width < 288.0);
        let fixed_during: Vec<_> = fixed_keys.iter().map(|key| rect(&rt, key)).collect();
        assert_eq!(fixed_during, fixed_before);
        let back_during = rect(&rt, "sidebar-workspace-back");
        assert!(back_during[0] < back_before[0]);

        click(&mut rt, "inspector-Git");
        let inspector_width = width(&rt, "orbit-inspector-pane");
        assert!(inspector_width > 0.0 && inspector_width < crate::ui::INSPECTOR_DEFAULT_WIDTH);
    }

    #[test]
    fn sidebar_removes_projects_row_and_opens_new_session_and_quick_launch() -> Result<()> {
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

        let has_key = |rt: &Runtime<State>, key: &str| {
            rt.elements()
                .iter()
                .any(|item| !item.exiting && item.key.as_deref() == Some(key))
        };
        let click = |rt: &mut Runtime<State>, key: &str| {
            let [x, y, w, h] = rt
                .elements()
                .into_iter()
                .find(|item| !item.exiting && item.key.as_deref() == Some(key))
                .unwrap_or_else(|| panic!("Missing element {key}"))
                .rect;
            rt.pointer_down(x + w / 2.0, y + h / 2.0);
            rt.pointer_up(x + w / 2.0, y + h / 2.0);
            rt.frame(0.0);
        };

        assert!(!has_key(&rt, "nav-projects"));

        click(&mut rt, "nav-new-session");
        assert!(has_key(&rt, "new-session-dialog"));
        assert!(has_key(&rt, "new-session-project"));
        assert!(has_key(&rt, "new-session-open-project"));
        assert!(has_key(&rt, "dialog-field-0"));
        assert!(has_key(&rt, "new-session-agent"));

        click(&mut rt, "new-session-agent");
        assert!(has_key(&rt, "new-session-agent-option-claude"));
        assert!(has_key(&rt, "new-session-agent-option-codex"));
        assert!(has_key(&rt, "new-session-agent-option-opencode"));
        assert!(has_key(&rt, "new-session-agent-option-shell"));
        click(&mut rt, "new-session-agent-option-claude");
        assert_eq!(
            dialogs::new_session_draft(&rt.state).map(|draft| draft.preset.as_str()),
            Some("claude")
        );

        click(&mut rt, "new-session-project");
        assert!(has_key(
            &rt,
            &format!("new-session-project-option-{project}")
        ));
        assert!(has_key(&rt, "new-session-project-add"));
        click(&mut rt, "new-session-close");
        assert!(rt.state.launch_menu.is_none());
        assert!(rt.state.dialog.is_some());
        click(&mut rt, "new-session-close");
        assert!(rt.state.dialog.is_none());

        let plus_key = format!("project-new-session-{project}");
        click(&mut rt, &plus_key);
        assert!(has_key(&rt, "launch-menu-search"));
        for preset in ["shell", "claude", "codex", "antigravity", "opencode"] {
            assert!(has_key(&rt, &format!("launch-option-{preset}")));
        }
        assert!(has_key(&rt, "launch-option-dialog"));
        click(&mut rt, "launch-option-dialog");
        assert!(has_key(&rt, "new-session-dialog"));
        assert_eq!(
            dialogs::new_session_draft(&rt.state).and_then(|draft| draft.project.as_deref()),
            Some(project.as_str())
        );

        store.shutdown()
    }
}
