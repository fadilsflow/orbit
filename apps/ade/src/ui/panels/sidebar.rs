mod sessions;

use super::*;
use crate::domain::Project;
use design::{divider_h, icon_control, icons, keycaps, small_action};
use rune::{Phase, PopupItem, PopupMenu};
use rune_kit::KeybindVariant;
use rune_kit::shell::{SidebarRow, SidebarSection};

pub(super) use sessions::session_row;
use sessions::sessions_list;

const SECTIONS: [(View, &str, &rune::Icon); 3] = [
    (View::Terminal, "Terminal", &icons::TERMINAL),
    (View::Tasks, "Tasks", &icons::CHECKLIST),
    (View::Control, "Control Center", &icons::STATUS),
];
const BADGE_PALETTE: [u32; 6] = [0x3b6ea5, 0x7c5295, 0x2e7d6b, 0xa86432, 0x5c6bc0, 0x8f4f63];

pub(in crate::ui) fn sidebar(
    s: &State,
    p: &Palette,
    k: &Kit,
    inset: rune::ChromeInsets,
    max_width: f32,
) -> El {
    let width = s.data.preferences.sidebar_width.clamp(220.0, max_width);
    let top_header = row()
        .key("sidebar-header")
        .w_full()
        .h(design::CHROME_HEIGHT)
        .center_y()
        .gap(4.0)
        .pl(inset.leading.max(12.0))
        .pr(6.0)
        .fill(p.surface)
        .window_drag()
        .child(label("Orbit", 13.0, 650.0, p.ink_bright).shrink())
        .child(
            icon_control(&icons::SIDEBAR_ACTIVE, "Hide sidebar (⌘B)")
                .disabled(s.view == View::Settings)
                .on_press(|s: &mut State| s.preferences(|prefs| prefs.sidebar_collapsed = true))
                .build(k)
                .key("sidebar-toggle"),
        );

    let mut body = col()
        .key("sidebar-body")
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .gap(3.0)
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
        let mut command = SidebarRow::new("Search commands")
            .avatar(design::mark(&icons::MAGNIFYING_GLASS, p.quiet))
            .height(30.0)
            .on_select(|s: &mut State, _| s.open_palette());
        if let Some(chord) = s
            .data
            .preferences
            .shortcuts
            .get("palette")
            .filter(|key| !key.is_empty())
        {
            command = command.trailing(keycaps(k, chord, KeybindVariant::Ghost));
        }
        body = body.child(
            command
                .build(k)
                .key("sidebar-search")
                .fill(p.input_bg)
                .mb(4.0),
        );
        body = body.child(
            SidebarRow::new("Projects")
                .avatar(design::mark(&icons::FOLDER, p.faint))
                .height(28.0)
                .title_style(rune::TextStyle::new(12.5, 440.0))
                .trailing(design::mark(&icons::CHEVRON_DOWN, p.faint))
                .on_select(projects_menu)
                .build(k)
                .key("nav-projects"),
        );
        for (view, name, icon) in SECTIONS {
            let active = s.view == view;
            let mark = design::mark(icon, if active { p.ink_bright } else { p.faint });
            body = body.child(
                nav_row(p, k, name, mark, active, move |s, _| s.set_view(view))
                    .key(format!("nav-{view:?}")),
            );
        }
        body = body.child(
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
            .child(divider_h(k).key("sidebar-nav-divider").my(4.0))
            .child(scroll("sessions-scroll", sessions_list(s, p, k)));
    }

    let mut footer = row()
        .key("sidebar-footer")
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

    let left = col()
        .key("sidebar")
        .w(width)
        .h_full()
        .min_w(200.0)
        .fill(p.surface)
        .child(top_header)
        .child(body)
        .child(footer);

    let divider = el()
        .key("sidebar-resize")
        .w(3.0)
        .h_full()
        .center()
        .cursor(rune::Cursor::ResizeEw)
        .role("separator")
        .label("Resize sidebar")
        .hover_fill(p.accent_solid.alpha(0.6))
        .child(el().w(1.0).h_full().fill(p.rule).a11y_hidden())
        .on_drag(move |s: &mut State, drag, _| match drag.phase {
            Phase::Down => drag.data = width,
            Phase::Move => {
                s.data.preferences.sidebar_width = (drag.data + drag.dx).clamp(220.0, max_width)
            }
            Phase::Up => {
                let width = if drag.cancelled() {
                    drag.data
                } else {
                    (drag.data + drag.dx).clamp(220.0, max_width)
                };
                s.data.preferences.sidebar_width = width;
                s.preferences(move |prefs| prefs.sidebar_width = width);
            }
        });
    row()
        .key("sidebar-shell")
        .h_full()
        .child(left)
        .child(divider)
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

fn projects_menu(s: &mut State, tx: &mut Tx) {
    let (archived, available): (Vec<_>, Vec<_>) =
        s.data.projects.iter().partition(|project| project.archived);
    let mut menu = PopupMenu::new()
        .item(PopupItem::new("open-folder", "Open project folder…").symbol("folder.badge.plus"));
    if !available.is_empty() {
        menu = menu.separator().items(available.into_iter().map(|project| {
            PopupItem::new(format!("open:{}", project.id), &project.name)
                .checked(
                    s.scope
                        .as_ref()
                        .is_some_and(|scope| scope.project == project.id),
                )
                .symbol("folder")
        }));
    }
    if !archived.is_empty() {
        let restorations = archived.into_iter().map(|project| {
            PopupItem::new(format!("restore:{}", project.id), &project.name)
                .symbol("arrow.uturn.backward")
        });
        menu = menu.separator().submenu(
            "Restore archived project",
            PopupMenu::new().items(restorations),
        );
    }
    tx.popup_menu(
        menu,
        "nav-projects",
        |s: &mut State, picked, tx| match picked {
            Some("open-folder") => dialogs::open_folder(s, tx),
            Some(key) if key.starts_with("open:") => {
                s.set_view(View::Terminal);
                s.select(Scope {
                    project: key[5..].into(),
                    worktree: None,
                });
            }
            Some(key) if key.starts_with("restore:") => {
                let id = key[8..].to_owned();
                s.change(move |core| core.store.archive_project(&id, false));
            }
            _ => {}
        },
    );
}

fn project_group(s: &State, project: &Project, p: &Palette, k: &Kit) -> El {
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
    SidebarRow::new(&project.name)
        .avatar(project_avatar(s, project, p))
        .height(29.0)
        .title_style(rune::TextStyle::new(
            12.5,
            if current { 620.0 } else { 500.0 },
        ))
        .trailing(design::mark(
            if expanded {
                &icons::CHEVRON_DOWN
            } else {
                &icons::CHEVRON_RIGHT
            },
            p.quiet,
        ))
        .on_select(move |s: &mut State, _| {
            let id = id.clone();
            s.preferences(move |prefs| {
                let expanded = prefs.sidebar_expanded_projects.entry(id).or_insert(true);
                *expanded = !*expanded;
            });
        })
        .build(k)
        .key(format!("project-group-{}", project.id))
        .on_secondary_press(move |_: &mut State, point, tx| project_menu(&context, point, tx))
}

fn project_avatar(s: &State, project: &Project, p: &Palette) -> El {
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

pub(in crate::ui) fn toolbar_menu(_: &mut State, tx: &mut Tx) {
    tx.popup_menu(
        PopupMenu::picker(
            [
                ("worktree", "New worktree"),
                ("tab+", "Increase tab text"),
                ("tab-", "Decrease tab text"),
                ("global+", "Increase terminal text"),
                ("global-", "Decrease terminal text"),
                ("reset", "Reset terminal zoom"),
                ("close-exited", "Close exited panes"),
            ],
            "",
        ),
        "workspace-menu",
        |s: &mut State, action, _| match action {
            Some("worktree") => s.dialog = Some(Dialog::new(Form::Worktree, &["", "HEAD"])),
            Some("tab+" | "tab-") => {
                if let Some(tabs) = &s.layout.tabs {
                    *s.tab_zoom.entry(tabs.active_id.clone()).or_default() +=
                        if action == Some("tab+") { 1.0 } else { -1.0 };
                }
            }
            Some("global+") => s.page_zoom += 1.0,
            Some("global-") => s.page_zoom -= 1.0,
            Some("close-exited") => {
                if let Some(scope) = s.scope.clone() {
                    s.request(move |core| core.close_exited(scope));
                }
            }
            Some("reset") => {
                s.page_zoom = 0.0;
                s.tab_zoom.clear();
                s.pane_zoom.clear();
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
            let center = |rt: &Runtime<State>, key| {
                let [x, y, w, h] = rt
                    .elements()
                    .into_iter()
                    .find(|item| !item.exiting && item.key.as_deref() == Some(key))
                    .unwrap_or_else(|| panic!("Missing sidebar element {key}"))
                    .rect;
                (x + w / 2.0, y + h / 2.0)
            };
            let click = |rt: &mut Runtime<State>, key| {
                let (x, y) = center(rt, key);
                rt.pointer_down(x, y);
                rt.pointer_up(x, y);
                rt.frame(0.0);
            };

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
            click(&mut rt, "nav-projects");
            assert!(rt.popup_menu().is_some());
            rt.resolve_popup(None)?;
            rt.frame(0.0);
            click(&mut rt, "sidebar-search");
            assert!(
                rt.elements()
                    .iter()
                    .any(|item| item.key.as_deref() == Some("palette-search"))
            );
        }
        store.shutdown()
    }
}
