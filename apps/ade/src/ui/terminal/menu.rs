use super::*;
use crate::{agent, domain::Session};
use rune::{PopupItem, PopupMenu};

fn session_is_agent(session: &Session) -> bool {
    session.is_agent_session
        || agent::is_provider(&session.preset)
        || session.native_provider.is_some()
        || session.native_id.is_some()
}

pub(in crate::ui) fn sidebar_session_menu(
    s: &mut State,
    id: &str,
    anchor: impl Into<rune::PopupAnchor>,
    tx: &mut Tx,
) {
    let Some(session) = s.data.sessions.iter().find(|session| session.id == id) else {
        return;
    };
    let mut menu = PopupMenu::new()
        .item(PopupItem::new("rename", "Rename…").symbol("pencil"))
        .item(
            PopupItem::new("pin", if session.pinned { "Unpin" } else { "Pin" })
                .symbol(if session.pinned { "pin.slash" } else { "pin" }),
        )
        .item(
            PopupItem::new(
                "unread",
                if session.unread {
                    "Mark as read"
                } else {
                    "Mark as unread"
                },
            )
            .symbol(if session.unread {
                "envelope.open"
            } else {
                "envelope.badge"
            }),
        )
        .separator()
        .item(PopupItem::new("info", "Session details").symbol("info.circle"));
    if !session.archived {
        if session.status == "running" {
            menu = menu.item(
                PopupItem::new(
                    "stop",
                    if session.is_chat() {
                        "Stop chat…"
                    } else {
                        "Stop terminal…"
                    },
                )
                .symbol("stop.circle"),
            );
        } else if session.resume_pending && !session_is_agent(session) {
            menu =
                menu.item(PopupItem::new("continue", "Continue shell").symbol("arrow.clockwise"));
        } else if session_is_agent(session) || agent::is_provider(provider_name(s, session)) {
            menu = menu.item(
                PopupItem::new("resume", "Resume exact conversation…").symbol("arrow.clockwise"),
            );
        }
        if session.agent_state(s.agents.get(id)).is_some() {
            let mut tasks = PopupMenu::new()
                .item(PopupItem::new("new-task", "Create task from session…").symbol("plus"))
                .item(PopupItem::new("link", "Link to task…").symbol("link"));
            if session.task_id.is_some() {
                tasks = tasks
                    .item(PopupItem::new("unlink", "Unlink from task").symbol("link.badge.minus"));
            }
            menu = menu.submenu("Task", tasks);
        }
    }
    let archive = if session.archived {
        PopupItem::new("restore", "Restore").symbol("arrow.uturn.backward")
    } else {
        PopupItem::new("archive", "Archive").symbol("archivebox")
    };
    menu = menu.separator().item(archive).item(
        PopupItem::new("delete", "Permanently delete…")
            .symbol("trash")
            .destructive(true),
    );
    show_session_menu(menu, id, anchor, tx);
}

pub(super) fn pane_session_menu(
    s: &mut State,
    id: &str,
    anchor: impl Into<rune::PopupAnchor>,
    tx: &mut Tx,
) {
    let Some(session) = s
        .data
        .sessions
        .iter()
        .find(|session| session.id == id)
        .cloned()
    else {
        return;
    };
    let mut entries = vec![
        ("open", "Open"),
        ("info", "Session details"),
        ("workspace", "Workspace details"),
        ("copy", "Copy terminal"),
        ("find", "Find in terminal"),
        ("pin", if session.pinned { "Unpin" } else { "Pin" }),
        ("zoom-in", "Increase pane text"),
        ("zoom-out", "Decrease pane text"),
    ];
    if session.status == "running" {
        entries.push(("stop", "Stop session"));
    } else if session.archived {
        entries.push(("restore", "Restore session"));
    } else {
        entries.extend([
            ("restart", "Restart session"),
            ("archive", "Archive session"),
        ]);
        if session.resume_pending && !session_is_agent(&session) {
            entries.push(("continue", "Continue shell"));
        }
        if session_is_agent(&session) || agent::is_provider(provider_name(s, &session)) {
            entries.push(("resume", "Resume exact conversation"));
        }
    }
    if agent::is_provider(&session.preset) || session.native_provider.is_some() {
        entries.push(("new-task", "Create task from session"));
        entries.push(("link", "Link to task…"));
        if session.task_id.is_some() {
            entries.push(("unlink", "Unlink from task"));
        }
    }
    show_session_menu(PopupMenu::picker(entries, ""), id, anchor, tx);
}

fn show_session_menu(menu: PopupMenu, id: &str, anchor: impl Into<rune::PopupAnchor>, tx: &mut Tx) {
    let id = id.to_owned();
    tx.popup_menu(menu, anchor, move |s: &mut State, action, tx| {
        let Some(session) = s
            .data
            .sessions
            .iter()
            .find(|session| session.id == id)
            .cloned()
        else {
            return;
        };
        if let Some(action) = action {
            session_action(s, session, action, tx);
        }
    });
}

fn session_action(s: &mut State, session: Session, action: &str, tx: &mut Tx) {
    let id = session.id.clone();
    match action {
        "open" => s.show_session(id),
        "rename" => s.dialog = Some(Dialog::new(Form::RenameSession(id), &[&session.title])),
        "info" => {
            s.dialog = Some(Dialog::new(
                Form::Session(id),
                &[
                    &session.title,
                    &session.notes,
                    &session.next_action,
                    session.native_id.as_deref().unwrap_or(""),
                ],
            ))
        }
        "workspace" => {
            let worktree = session
                .worktree
                .as_ref()
                .map(|path| format!(" · worktree {}", path.display()))
                .unwrap_or_default();
            s.notice = Some(format!("Workspace: {}{}", session.cwd.display(), worktree));
        }
        "copy" => copy_selection(s, &id, tx),
        "find" => s.dialog = Some(Dialog::new(Form::Find(id), &[""])),
        "zoom-in" => *s.pane_zoom.entry(id).or_default() += 1.0,
        "zoom-out" => *s.pane_zoom.entry(id).or_default() -= 1.0,
        "pin" => s.change(move |core| core.store.pin_session(&id, !session.pinned)),
        "unread" => s.change(move |core| core.store.mark_session_unread(&id, !session.unread)),
        "stop" => s.dialog = Some(Dialog::new(Form::Stop(id), &[])),
        "continue" => s.request(move |core| core.restart(&id, true, false)),
        "restart" => s.dialog = Some(Dialog::new(Form::Restart(id, false), &[""])),
        "resume" => s.dialog = Some(Dialog::new(Form::Restart(id, true), &["", ""])),
        "archive" if session.status == "running" => {
            s.dialog = Some(Dialog::new(Form::ArchiveSession(id), &[]));
        }
        "archive" => s.request(move |core| {
            core.retire_session(&id, crate::workspace::RetireSession::Archive)
        }),
        "restore" => s.change(move |core| core.store.archive_session(&id, false)),
        "delete" => s.dialog = Some(Dialog::new(Form::DeleteSession(id), &[])),
        "new-task" => crate::ui::panels::task_from_session(s, &session),
        "link" => s.dialog = Some(Dialog::new(Form::Link(id), &[""])),
        "unlink" => s.change(move |core| core.store.link_session(&id, None)),
        _ => {}
    }
}
