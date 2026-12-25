use super::*;
use crate::{
    agent,
    domain::{AgentState, Session},
};
use design::provider_glyph;
use rune_kit::shell::RowStatus;

pub(super) fn sessions_list(s: &State, p: Paint, layer: &mut Vec<El>) -> El {
    let prefs = &s.data.preferences;
    let grouped = prefs.sidebar_group_by_project && !s.show_archived_sessions;
    let title = if s.show_archived_sessions {
        "Archived"
    } else if grouped {
        "Projects"
    } else {
        "Recents"
    };
    let collapsed = prefs.sidebar_sessions_collapsed;
    let mut header = SidebarRow::new(title)
        .height(p.m.row_h_compact)
        .title_style(p.row_title())
        .on_select(|s: &mut State, _| {
            let collapsed = !s.data.preferences.sidebar_sessions_collapsed;
            s.data.preferences.sidebar_sessions_collapsed = collapsed;
            s.preferences(move |prefs| prefs.sidebar_sessions_collapsed = collapsed);
        });
    if !s.show_archived_sessions {
        header = header.trailing(
            design::icon_control(&icons::SLIDERS, "Session filters")
                .variant(rune_kit::IconButtonVariant::Ghost)
                .side(24.0)
                .on_press(session_filters)
                .build(p.k)
                .key("session-filters")
                .group_opacity(0.0, 1.0),
        );
    }
    let header = header
        .build(p.k)
        .key("session-list-trigger")
        .role("button")
        .expanded(!collapsed);
    let mut sessions = s
        .data
        .sessions
        .iter()
        .filter(|session| {
            let Some(state) = session.agent_state(s.agents.get(&session.id)) else {
                return false;
            };
            if s.show_archived_sessions {
                return session.archived;
            }
            !session.archived
                && (session.status == "running" || session.resume_pending)
                && s.data
                    .projects
                    .iter()
                    .any(|project| project.id == session.project_id && !project.archived)
                && (!prefs.sidebar_active_only
                    || (session.status == "running"
                        && (state != AgentState::Stopped || s.agents.contains_key(&session.id))))
                && prefs
                    .sidebar_project_filter
                    .as_ref()
                    .is_none_or(|id| id == &session.project_id)
        })
        .collect::<Vec<_>>();
    sessions.sort_by(|a, b| {
        b.pinned
            .cmp(&a.pinned)
            .then_with(|| b.last_used.cmp(&a.last_used))
    });
    let mut rows = Vec::new();
    if grouped {
        for project in s.data.projects.iter().filter(|project| {
            !project.archived
                && prefs
                    .sidebar_project_filter
                    .as_ref()
                    .is_none_or(|id| id == &project.id)
        }) {
            let group: Vec<_> = sessions
                .iter()
                .copied()
                .filter(|session| session.project_id == project.id)
                .collect();
            if prefs.sidebar_active_only && group.is_empty() {
                continue;
            }
            let project_rows = group
                .into_iter()
                .map(|session| session_row(s, session, true, p))
                .collect();
            rows.push(project_group(s, project, project_rows, p, layer));
        }
    } else {
        rows.extend(
            sessions
                .iter()
                .map(|session| session_row(s, session, false, p)),
        );
    }
    if sessions.is_empty()
        && (!grouped
            || prefs.sidebar_active_only
            || s.data.projects.iter().all(|project| project.archived))
    {
        rows.push(
            label(
                if s.show_archived_sessions {
                    "No archived sessions"
                } else if prefs.sidebar_active_only {
                    "No active agents"
                } else {
                    "No active sessions"
                },
                13.0,
                440.0,
                p.muted(),
            )
            .px(p.m.sidebar_px)
            .py(8.0)
            .wrap(),
        );
    }
    let mut section = col()
        .key("session-list-shell")
        .role("group")
        .label(title)
        .w_full()
        .gap(2.0)
        .motion(p.k.motion.disclosure)
        .child(header);
    if !collapsed {
        section = section.children(rows);
    }
    section
}

fn session_filters(s: &mut State, tx: &mut Tx) {
    let prefs = &s.data.preferences;
    let mut projects = PopupMenu::new().item(
        PopupItem::new("project-all", "All projects")
            .checked(prefs.sidebar_project_filter.is_none()),
    );
    projects = projects.items(
        s.data
            .projects
            .iter()
            .filter(|project| !project.archived)
            .map(|project| {
                PopupItem::new(format!("project:{}", project.id), &project.name)
                    .checked(prefs.sidebar_project_filter.as_ref() == Some(&project.id))
            }),
    );
    let menu = PopupMenu::new()
        .item(PopupItem::new("group", "Group by project").checked(prefs.sidebar_group_by_project))
        .item(PopupItem::new("active", "Active agents only").checked(prefs.sidebar_active_only))
        .submenu("Project filter", projects);
    tx.popup_menu(menu, "session-filters", |s: &mut State, picked, _| {
        let Some(picked) = picked.map(str::to_owned) else {
            return;
        };
        s.preferences(move |prefs| match picked.as_str() {
            "group" => prefs.sidebar_group_by_project = !prefs.sidebar_group_by_project,
            "active" => prefs.sidebar_active_only = !prefs.sidebar_active_only,
            "project-all" => prefs.sidebar_project_filter = None,
            _ if picked.starts_with("project:") => {
                prefs.sidebar_project_filter = Some(picked[8..].to_owned())
            }
            _ => {}
        });
    });
}

pub(in crate::ui::panels) fn session_row(
    s: &State,
    session: &Session,
    grouped: bool,
    p: Paint,
) -> El {
    let open = session.id.clone();
    let context = session.id.clone();
    let provider = terminal::provider_name(s, session);
    let state = session.agent_state(s.agents.get(&session.id));
    let active = s.view == View::Terminal && s.layout.focus.as_ref() == Some(&session.id);
    let project = s
        .data
        .projects
        .iter()
        .find(|project| project.id == session.project_id);
    let provider_icon = if agent::is_provider(provider) {
        provider_glyph(provider)
    } else {
        &icons::PROVIDERS
    };
    let provider_ink = if active || session.unread {
        p.k.c.text_strong
    } else {
        p.muted()
    };
    let provider_mark = design::mark(provider_icon, provider_ink);
    if !grouped {
        let mut leading = row()
            .key(format!("session-icons-{}", session.id))
            .size(40.0, 20.0)
            .gap(8.0)
            .center_y();
        if let Some(project) = project {
            leading = leading.child(
                el().key(format!("session-project-icon-{}", session.id))
                    .size(16.0, 16.0)
                    .center()
                    .clip_soft(0.0)
                    .child(project_avatar(s, project, p).scale(0.89)),
            );
        }
        leading = leading.child(
            el().key(format!("session-agent-icon-{}", session.id))
                .size(16.0, 16.0)
                .center()
                .child(rune::icon(provider_icon, 16.0).color(provider_ink)),
        );
        let open = session.id.clone();
        let context = session.id.clone();
        let mut recent = row()
            .key(format!("session-{}", session.id))
            .w_full()
            .h(p.m.row_h_compact)
            .px(p.m.sidebar_px)
            .gap(10.0)
            .center_y()
            .radius(p.m.radii.md)
            .hover_fill(if active { p.k.c.layer_03 } else { p.k.c.hover })
            .fill(if active {
                p.k.c.layer_03
            } else {
                Color::TRANSPARENT
            })
            .focusable(true)
            .focus_selected(active)
            .role("button")
            .label(format!("{}, {provider}", session.title))
            .child(leading)
            .child(
                text(&session.title)
                    .font(p.row_title())
                    .color(p.text())
                    .grow(1.0)
                    .shrink()
                    .truncate(),
            );
        if session.pinned {
            recent = recent.child(
                design::mark(&design::PIN, p.accent())
                    .key(format!("session-pin-{}", session.id))
                    .help("Pinned"),
            );
        }
        if session.unread {
            recent = recent.child(el().size(6.0, 6.0).radius(3.0).fill(p.accent()));
        }
        if matches!(state, Some(AgentState::Ready)) {
            recent = recent.child(el().size(6.0, 6.0).radius(3.0).border(1.0, p.muted()));
        }
        return recent
            .on_press(move |s: &mut State| {
                let id = open.clone();
                let Some(session) = s
                    .data
                    .sessions
                    .iter()
                    .find(|session| session.id == id)
                    .cloned()
                else {
                    return;
                };
                if session.resume_pending
                    || (session.status == "exited"
                        && matches!(
                            session.agent_state(s.agents.get(&id)),
                            Some(AgentState::Done | AgentState::Stopped)
                        )
                        && session.native_id.is_some())
                {
                    s.request(move |core| core.restart(&id, true, false));
                } else {
                    s.show_session(id);
                }
            })
            .on_secondary_press(move |s: &mut State, point, tx| {
                terminal::sidebar_session_menu(s, &context, point, tx)
            });
    }
    let avatar = if !grouped {
        if let Some(project) = project {
            el().key(format!("session-icons-{}", session.id))
                .size(23.0, 16.0)
                .child(
                    el().key(format!("session-project-icon-{}", session.id))
                        .size(11.0, 11.0)
                        .absolute(0.0, 0.0)
                        .center()
                        .clip_soft(0.0)
                        .child(project_avatar(s, project, p).scale(0.65)),
                )
                .child(
                    row()
                        .key(format!("session-agent-icon-{}", session.id))
                        .size(11.0, 11.0)
                        .absolute(12.0, 0.0)
                        .fill(p.k.c.bg_base)
                        .center()
                        .child(rune::icon(provider_icon, 10.0).color(provider_ink)),
                )
        } else {
            el().size(34.0, 18.0).center().child(provider_mark)
        }
    } else {
        provider_mark
    };
    let mut item = SidebarRow::new(&session.title)
        .avatar(
            el().size(34.0, 18.0)
                .key(format!("session-avatar-slot-{}", session.id))
                .center()
                .child(avatar),
        )
        .depth(if grouped { 2 } else { 0 })
        .height(p.m.row_h_compact)
        .selected(active)
        .title_style(p.row_title());
    if !session.archived {
        item = item.on_select(move |s: &mut State, _| {
            let id = open.clone();
            let Some(session) = s
                .data
                .sessions
                .iter()
                .find(|session| session.id == id)
                .cloned()
            else {
                return;
            };
            if session.resume_pending
                || (session.status == "exited"
                    && matches!(
                        session.agent_state(s.agents.get(&id)),
                        Some(AgentState::Done | AgentState::Stopped)
                    )
                    && session.native_id.is_some())
            {
                s.request(move |core| core.restart(&id, true, false));
            } else {
                s.show_session(id);
            }
        });
    }
    if session.unread {
        item = item.trailing(
            el().size(6.0, 6.0)
                .radius(3.0)
                .fill(p.accent())
                .a11y_hidden(),
        );
    }
    if session.pinned {
        item = item.trailing(
            design::mark(&design::PIN, p.accent())
                .key(format!("session-pin-{}", session.id))
                .help("Pinned"),
        );
    }
    let status = match state {
        _ if session.archived => Some(RowStatus::Other(design::mark(&icons::ARCHIVE, p.faint()))),
        Some(AgentState::Working) => Some(RowStatus::Busy),
        Some(AgentState::Attention) => Some(RowStatus::Attention),
        Some(AgentState::Paused) => Some(RowStatus::Other(design::mark(
            &icons::OUTLINE_ROTATE_CLOCKWISE,
            p.warning(),
        ))),
        Some(AgentState::Done) => Some(RowStatus::Other(design::mark(&icons::CHECK, p.success()))),
        Some(AgentState::Stopped) => Some(RowStatus::Other(design::mark(&icons::STOP, p.muted()))),
        Some(AgentState::Failed) => Some(RowStatus::Other(design::mark(
            &icons::CIRCLE_XMARK,
            p.danger(),
        ))),
        Some(AgentState::Ready) => Some(RowStatus::Other(
            el().size(6.0, 6.0).radius(3.0).border(1.0, p.muted()),
        )),
        None => None,
    };
    if let Some(status) = status {
        item = item.status(status);
    }
    let lifecycle = if session.archived {
        "Archived"
    } else {
        state.map_or("Terminal", AgentState::label)
    };
    let mut description = vec![lifecycle];
    if session.pinned {
        description.push("Pinned");
    }
    if session.unread {
        description.push("Unread");
    }
    let description = description.join(" · ");
    let provider = if agent::is_provider(provider) {
        agent::label(provider)
    } else {
        "Agent"
    };
    let project = project.map_or("", |item| item.name.as_str());
    item.build(p.k)
        .key(format!("session-{}", session.id))
        .min_w(0.0)
        .label(format!(
            "{}, {project}, {provider}, {description}",
            session.title
        ))
        .help(format!("{} · {provider} · {description}", session.title))
        .on_secondary_press(move |s: &mut State, point, tx| {
            terminal::sidebar_session_menu(s, &context, point, tx)
        })
}
