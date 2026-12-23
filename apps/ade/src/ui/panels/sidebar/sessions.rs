use super::*;
use crate::{
    agent,
    domain::{AgentState, Session},
};
use design::provider_glyph;
use rune_kit::shell::RowStatus;

pub(super) fn sessions_list(s: &State, p: &Palette, k: &Kit) -> El {
    let prefs = &s.data.preferences;
    let grouped = prefs.sidebar_group_by_project && !s.show_archived_sessions;
    let title = if s.show_archived_sessions {
        "Archived"
    } else if grouped {
        "Project sessions"
    } else {
        "Recents"
    };
    let mut list = SidebarSection::new(title).key("session-list");
    if !s.show_archived_sessions {
        list = list.action(
            icon_control(&icons::SLIDERS, "Session filters")
                .pressed(
                    grouped || prefs.sidebar_active_only || prefs.sidebar_project_filter.is_some(),
                )
                .side(24.0)
                .on_press(session_filters)
                .build(k)
                .key("session-filters"),
        );
    }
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
            list = list.row(project_group(s, project, p, k));
            if prefs
                .sidebar_expanded_projects
                .get(&project.id)
                .copied()
                .unwrap_or(true)
            {
                list = list.rows(
                    group
                        .into_iter()
                        .map(|session| session_row(s, session, true, p, k)),
                );
            }
        }
    } else {
        list = list.rows(
            sessions
                .iter()
                .map(|session| session_row(s, session, false, p, k)),
        );
    }
    if sessions.is_empty()
        && (!grouped
            || prefs.sidebar_active_only
            || s.data.projects.iter().all(|project| project.archived))
    {
        list = list.row(
            label(
                if s.show_archived_sessions {
                    "No archived sessions"
                } else if prefs.sidebar_active_only {
                    "No active agents"
                } else {
                    "No active sessions"
                },
                12.0,
                440.0,
                p.quiet,
            )
            .px(8.0)
            .py(7.0)
            .wrap(),
        );
    }
    list.build(k)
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
    p: &Palette,
    k: &Kit,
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
    let provider_mark = design::mark(
        if agent::is_provider(provider) {
            provider_glyph(provider)
        } else {
            &icons::PROVIDERS
        },
        if active || session.unread {
            p.ink_bright
        } else {
            p.quiet
        },
    );
    let mut item = SidebarRow::new(&session.title)
        .avatar(provider_mark)
        .depth(u8::from(grouped))
        .height(30.0)
        .selected(active)
        .title_style(rune::TextStyle::new(
            12.5,
            if active || session.unread {
                620.0
            } else {
                460.0
            },
        ));
    if let Some(project) = project.filter(|_| !grouped) {
        item = item
            .height(42.0)
            .subtitle(&project.name)
            .subtitle_color(p.quiet);
    }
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
        item = item.trailing(el().size(6.0, 6.0).radius(3.0).fill(p.accent).a11y_hidden());
    }
    if session.pinned {
        item = item.trailing(label("◆", 10.0, 700.0, p.accent).help("Pinned"));
    }
    let status = match state {
        _ if session.archived => Some(RowStatus::Other(design::mark(&icons::ARCHIVE, p.faint))),
        Some(AgentState::Working) => Some(RowStatus::Busy),
        Some(AgentState::Attention) => Some(RowStatus::Attention),
        Some(AgentState::Paused) => Some(RowStatus::Other(design::mark(
            &icons::OUTLINE_ROTATE_CLOCKWISE,
            p.amber,
        ))),
        Some(AgentState::Done) => Some(RowStatus::Other(design::mark(&icons::CHECK, p.green))),
        Some(AgentState::Stopped) => Some(RowStatus::Other(design::mark(&icons::STOP, p.quiet))),
        Some(AgentState::Failed) => {
            Some(RowStatus::Other(design::mark(&icons::CIRCLE_XMARK, p.red)))
        }
        Some(AgentState::Ready) => Some(RowStatus::Other(
            el().size(6.0, 6.0).radius(3.0).border(1.0, p.quiet),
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
    item.build(k)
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
