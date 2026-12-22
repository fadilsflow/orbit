use super::*;
use crate::domain::{Project, Session};
use design::{divider_h, icon_control, icons, provider_glyph, search_field, small_action};
use rune::{Phase, PopupMenu};
use rune_kit::shell::{RowStatus, SidebarRow, SidebarSection};

const SECTIONS: [(View, &str, &rune::Icon); 3] = [
    (View::Terminal, "Terminal", &icons::TERMINAL),
    (View::Tasks, "Tasks", &icons::CHECKLIST),
    (View::Control, "Control Center", &icons::STATUS),
];

const BADGE_PALETTE: [u32; 6] = [0x3b6ea5, 0x7c5295, 0x2e7d6b, 0xa86432, 0x5c6bc0, 0x8f4f63];

pub(in crate::ui) fn sidebar(s: &State, p: &Palette, k: &Kit, inset: rune::ChromeInsets) -> El {
    let width = s.data.preferences.sidebar_width.clamp(220.0, 410.0);

    // Unified top sidebar header inside the 38px window titlebar band (exact Orca layout).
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
        )
        .child(el().key("sidebar-header-spacer").grow(1.0))
        .child(
            icon_control(&icons::CHEVRON_LEFT, "Workspace back")
                .disabled(s.workspace_index == 0)
                .on_press(|s: &mut State| s.navigate(-1))
                .build(k)
                .key("workspace-back"),
        )
        .child(
            icon_control(&icons::CHEVRON_RIGHT, "Workspace forward")
                .disabled(s.workspace_index.saturating_add(1) >= s.workspace_history.len())
                .on_press(|s: &mut State| s.navigate(1))
                .build(k)
                .key("workspace-forward"),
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
        body = body.child(
            search_field(k, "Search", &s.sidebar_filter, |s| &mut s.sidebar_filter)
                .key("sidebar-search")
                .mb(4.0),
        );
        for (view, name, icon) in SECTIONS {
            let active = s.view == view;
            let mark = design::mark(icon, if active { p.ink_bright } else { p.faint });
            body = body.child(
                nav_row(p, k, name, mark, active, move |s, _| s.set_view(view))
                    .key(format!("nav-{view:?}")),
            );
        }
        body = body.child(divider_h(k).key("sidebar-nav-divider").my(6.0));
        let query = s.sidebar_filter.text.trim().to_lowercase();
        let header_actions = row()
            .key("projects-actions")
            .center_y()
            .gap(1.0)
            .child(
                design::icon_control(&icons::ARCHIVE, "Show archived projects")
                    .pressed(s.show_archived)
                    .side(22.0)
                    .on_press(|s: &mut State| s.show_archived = !s.show_archived)
                    .build(k)
                    .key("archive-project-filter"),
            )
            .child(
                small_action(k, &icons::PLUS, "Open project folder", dialogs::open_folder)
                    .key("add-project"),
            );
        let mut projects_section = SidebarSection::new("Projects")
            .key("projects-section")
            .action(header_actions);
        for (index, project) in s.data.projects.iter().enumerate() {
            if project.archived && !s.show_archived {
                continue;
            }
            let matches_project = project.name.to_lowercase().contains(&query);
            let selected = s
                .scope
                .as_ref()
                .is_some_and(|scope| scope.project == project.id);
            let sessions = s
                .data
                .sessions
                .iter()
                .filter(|session| {
                    session.project_id == project.id
                        && (s.history || (session.status == "running" && !session.archived))
                        && (matches_project || session.title.to_lowercase().contains(&query))
                })
                .collect::<Vec<_>>();
            if !matches_project && sessions.is_empty() {
                continue;
            }
            projects_section = projects_section.row(project_row(s, project, index, selected, p, k));
            if selected
                && let Some(status) = &s.git
                && !status.worktrees.is_empty()
            {
                for tree in &status.worktrees {
                    let primary = tree.path == project.path;
                    let tree_scope = Scope {
                        project: project.id.clone(),
                        worktree: (!primary).then(|| tree.path.clone()),
                    };
                    let is_selected = s.scope.as_ref() == Some(&tree_scope);
                    let name = if primary {
                        "Main checkout".into()
                    } else {
                        tree.branch.clone().unwrap_or_else(|| {
                            tree.path
                                .file_name()
                                .map_or("Detached".into(), |v| v.to_string_lossy().into_owned())
                        })
                    };
                    let right = tree_scope.clone();
                    let path = tree.path.clone();
                    let locked = tree.locked || tree.primary;
                    let worktree_icon = design::mark(
                        &icons::BRANCH,
                        if is_selected { p.ink_bright } else { p.faint },
                    );
                    let mut tree_row = SidebarRow::new(&name)
                        .avatar(worktree_icon)
                        .depth(1)
                        .height(26.0)
                        .title_style(rune::TextStyle::new(
                            12.0,
                            if is_selected { 580.0 } else { 440.0 },
                        ))
                        .on_select(move |s: &mut State, _| s.select(tree_scope.clone()))
                        .build(k)
                        .key(format!("worktree-{}", tree.path.display()))
                        .min_w(0.0);
                    if is_selected {
                        tree_row = tree_row
                            .fill(p.hover)
                            .border_sides([0.0, 0.0, 0.0, 2.0], p.accent_solid);
                    }
                    projects_section = projects_section.row(tree_row.on_secondary_press(
                        move |s: &mut State, point, tx| {
                            let scope = right.clone();
                            let path = path.clone();
                            let mut entries = vec![("open", "Switch checkout")];
                            if !locked {
                                entries.push(("remove", "Remove worktree"));
                            }
                            tx.popup_menu(
                                PopupMenu::picker(entries, ""),
                                point,
                                move |s: &mut State, picked, _| match picked {
                                    Some("open") => s.select(scope),
                                    Some("remove") => {
                                        s.dialog =
                                            Some(Dialog::new(Form::RemoveWorktree(path), &[""]))
                                    }
                                    _ => {}
                                },
                            );
                            let _ = s;
                        },
                    ));
                }
            }
            if selected || !query.is_empty() {
                for session in sessions.into_iter().filter(|session| {
                    s.history
                        || s.scope
                            .as_ref()
                            .is_none_or(|scope| scope.worktree == session.worktree)
                }) {
                    projects_section = projects_section.row(session_row(s, session, p, k));
                }
            }
        }
        body = body.child(scroll("projects-scroll", projects_section.build(k)));
    }

    let footer = row()
        .key("sidebar-footer")
        .w_full()
        .h(34.0)
        .center_y()
        .gap(2.0)
        .px(8.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], p.rule)
        .child(
            small_action(k, &icons::SETTINGS_GEAR, "Settings (⌘,)", |s, _| {
                s.set_view(View::Settings)
            })
            .key("settings"),
        )
        .child(
            design::icon_control(
                &icons::ARCHIVE,
                if s.history {
                    "Show live sessions"
                } else {
                    "Session history"
                },
            )
            .pressed(s.history)
            .side(24.0)
            .on_press(|s: &mut State| s.history = !s.history)
            .build(k)
            .key("session-history"),
        )
        .child(
            small_action(
                k,
                &icons::MAGNIFYING_GLASS,
                "Command palette (⌘K)",
                |s, _| s.dialog = Some(Dialog::new(Form::Palette, &[""])),
            )
            .key("sidebar-palette"),
        )
        .child(el().key("sidebar-footer-spacer").grow(1.0))
        .child(
            small_action(k, &icons::SPLIT, "Split right (⌘D)", |s, _| {
                s.launch(Launch {
                    preset: "shell".into(),
                    direction: Some(Direction::Horizontal),
                    ..Launch::default()
                })
            })
            .key("sidebar-split-right"),
        )
        .child(
            small_action(k, &icons::PLUS, "New shell (⌘T)", |s, _| {
                s.launch(Launch {
                    preset: "shell".into(),
                    ..Launch::default()
                })
            })
            .key("sidebar-new-shell"),
        );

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
                s.data.preferences.sidebar_width = (drag.data + drag.dx).clamp(220.0, 410.0)
            }
            Phase::Up => {
                let width = if drag.cancelled() {
                    drag.data
                } else {
                    (drag.data + drag.dx).clamp(220.0, 410.0)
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

pub(in crate::ui) fn compact_nav(s: &State, p: &Palette, k: &Kit, inset: rune::ChromeInsets) -> El {
    let mut rail = col()
        .key("compact-navigation")
        .w(52.0)
        .h_full()
        .items_center()
        .gap(6.0)
        .pt(inset.top.max(8.0) + 2.0)
        .pb(8.0)
        .fill(p.surface)
        .border_sides([0.0, 1.0, 0.0, 0.0], p.rule)
        .child(
            design::icon_button(k, &icons::FOLDER, "Projects", |s, tx| {
                let mut choices = vec![("open-folder".into(), "Open project folder…".into())];
                choices.extend(
                    s.data
                        .projects
                        .iter()
                        .filter(|project| !project.archived)
                        .map(|project| (project.id.clone(), project.name.clone())),
                );
                let current = s
                    .scope
                    .as_ref()
                    .map(|scope| scope.project.clone())
                    .unwrap_or_default();
                dialogs::picker(s, tx, "compact-projects", &current, choices, |s, id, tx| {
                    if id == "open-folder" {
                        dialogs::open_folder(s, tx);
                    } else {
                        s.select(Scope {
                            project: id,
                            worktree: None,
                        });
                    }
                });
            })
            .key("compact-projects"),
        )
        .child(divider_h(k).key("compact-divider").w(24.0).my(2.0));
    for (view, name, icon) in SECTIONS {
        rail = rail.child(
            design::icon_control(icon, name)
                .pressed(s.view == view)
                .on_press(move |s: &mut State| s.set_view(view))
                .build(k)
                .key(format!("nav-{view:?}")),
        );
    }
    rail.child(el().key("compact-spacer").grow(1.0)).child(
        design::icon_button(k, &icons::SETTINGS_GEAR, "Settings (⌘,)", |s, _| {
            s.set_view(View::Settings)
        })
        .key("settings"),
    )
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

fn project_row(
    s: &State,
    project: &Project,
    index: usize,
    selected: bool,
    p: &Palette,
    k: &Kit,
) -> El {
    let id = project.id.clone();
    let scope = Scope {
        project: id.clone(),
        worktree: None,
    };
    let context = project.clone();
    let more = project.clone();
    let appearance = project.appearance.as_ref();
    let value = appearance
        .and_then(|data| data["value"].as_str())
        .unwrap_or("");
    let glyph_color = if selected { p.ink_bright } else { p.quiet };
    let monogram_bg = Color::srgb(BADGE_PALETTE[index % BADGE_PALETTE.len()]);
    let fallback = || match appearance.and_then(|data| data["kind"].as_str()) {
        Some("emoji") if !value.is_empty() => {
            label(value, 12.0, 500.0, glyph_color).w(18.0).center()
        }
        Some("letters") if !value.is_empty() => el()
            .size(18.0, 18.0)
            .radius(4.0)
            .fill(monogram_bg)
            .center()
            .child(label(value, 8.5, 700.0, Color::WHITE)),
        Some("github") => design::mark(&icons::GITHUB, glyph_color),
        Some("icon") => {
            let icon = match value {
                "code" => &icons::CODE,
                "terminal" => &icons::TERMINAL,
                "branch" => &icons::BRANCH,
                "globe" => &icons::GLOBE,
                "rocket" => &icons::WORKSPACE_NEW,
                "box" => &icons::CUBE,
                _ => &icons::FOLDER,
            };
            el().size(18.0, 18.0)
                .radius(4.0)
                .fill(if selected {
                    p.accent_solid.alpha(0.24)
                } else {
                    p.elevated
                })
                .center()
                .child(rune::icon(icon, 11.5).color(glyph_color))
        }
        _ => el()
            .size(18.0, 18.0)
            .radius(4.0)
            .fill(monogram_bg)
            .center()
            .child(label(
                project_monogram(&project.name),
                8.5,
                700.0,
                Color::WHITE,
            )),
    };
    let avatar = appearance.and_then(|appearance| {
        (appearance["kind"] == "github")
            .then(|| s.avatars.get(value))
            .flatten()
    });
    let leading = match avatar {
        Some(super::super::avatar::Avatar::Ready(image)) if !image.is_not_found() => el()
            .size(18.0, 18.0)
            .radius(4.0)
            .pixels_fit(image.pixels(), rune::SurfaceFit::Fill),
        Some(super::super::avatar::Avatar::Unavailable(message)) => {
            fallback().help(message.clone())
        }
        _ => fallback(),
    };
    let row_el = SidebarRow::new(&project.name)
        .avatar(leading)
        .height(29.0)
        .title_style(rune::TextStyle::new(
            12.5,
            if selected { 620.0 } else { 490.0 },
        ))
        .trailing(
            small_action(k, &icons::OUTLINE_DOTS, "Project actions", move |_, tx| {
                project_menu(&more, format!("project-menu-{}", more.id), tx)
            })
            .key(format!("project-menu-{id}"))
            .label("Project actions"),
        )
        .on_select(move |s: &mut State, _| s.select(scope.clone()))
        .build(k)
        .key(format!("project-{id}"))
        .min_w(0.0)
        .on_secondary_press(move |_: &mut State, point, tx| project_menu(&context, point, tx));
    if selected {
        row_el.fill(p.hover)
    } else {
        row_el
    }
}

fn project_menu(project: &Project, anchor: impl Into<rune::PopupAnchor>, tx: &mut Tx) {
    let project = project.clone();
    tx.popup_menu(
        PopupMenu::picker(
            [
                ("rename", "Rename project"),
                ("appearance", "Project appearance"),
                ("open", "Reveal in Finder"),
                ("up", "Move project up"),
                ("down", "Move project down"),
                ("remove", "Remove project…"),
                ("pin", if project.pinned { "Unpin" } else { "Pin" }),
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
        move |s: &mut State, picked, tx| {
            let id = project.id.clone();
            match picked {
                Some("rename") => {
                    s.dialog = Some(Dialog::new(Form::ProjectName(id), &[&project.name]))
                }
                Some("appearance") => {
                    let settings = project.appearance.as_ref();
                    let get =
                        |key: &str| settings.and_then(|value| value[key].as_str()).unwrap_or("");
                    s.dialog = Some(Dialog::new(
                        Form::Appearance(id),
                        &[get("kind"), get("value")],
                    ));
                }
                Some("open") => {
                    if let Err(error) = tx.reveal_path(&project.path) {
                        s.notice = Some(error.to_string());
                    }
                }
                Some("up" | "down") => {
                    let offset = if picked == Some("up") { -1 } else { 1 };
                    s.change(move |core| core.store.reorder_project(&id, offset));
                }
                Some("remove") => s.dialog = Some(Dialog::new(Form::RemoveProject(id), &[])),
                Some("pin") => s.change(move |core| core.store.pin_project(&id, !project.pinned)),
                Some("archive") => {
                    s.change(move |core| core.store.archive_project(&id, !project.archived))
                }
                _ => {}
            }
        },
    );
}

pub(super) fn session_row(s: &State, session: &Session, p: &Palette, k: &Kit) -> El {
    let open = session.id.clone();
    let more = session.id.clone();
    let secondary = session.id.clone();
    let observed = s.agents.get(&session.id);
    let provider = observed
        .map(|(agent, _)| agent.as_str())
        .or(session.native_provider.as_deref())
        .unwrap_or(&session.preset);
    let activity = observed.and_then(|(_, value)| value.as_deref());
    let active = s.layout.focus.as_ref() == Some(&session.id);
    let running = session.status == "running";
    let status = match activity {
        Some("working") => Some(RowStatus::Busy),
        Some("waiting") => Some(RowStatus::Attention),
        Some("done") => Some(RowStatus::Unread),
        Some("error") => Some(RowStatus::Other(
            el().size(7.0, 7.0).radius(3.5).fill(p.red),
        )),
        _ if running => Some(RowStatus::Other(
            el().size(6.0, 6.0).radius(3.0).fill(p.green),
        )),
        _ => None,
    };
    let mut item = SidebarRow::new(&session.title)
        .avatar(design::mark(
            provider_glyph(provider),
            if active { p.ink_bright } else { p.quiet },
        ))
        .depth(1)
        .height(27.0)
        .selected(active)
        .title_style(rune::TextStyle::new(
            12.0,
            if active { 580.0 } else { 440.0 },
        ))
        .trailing(
            small_action(k, &icons::OUTLINE_DOTS, "Session actions", move |s, tx| {
                terminal::session_menu(s, &more, tx)
            })
            .label("Session actions"),
        )
        .on_select(move |s: &mut State, _| s.show_session(open.clone()));
    if let Some(status) = status {
        item = item.status(status);
    }
    if let Some(activity) = activity {
        item = item.detail(activity);
    } else if session.archived {
        item = item.detail("archived");
    } else if !running {
        item = item.detail("exited");
    }
    item.build(k)
        .key(format!("session-{}", session.id))
        .min_w(0.0)
        .on_secondary_press(move |s: &mut State, _, tx| terminal::session_menu(s, &secondary, tx))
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
