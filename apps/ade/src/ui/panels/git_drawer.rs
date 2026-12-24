use super::*;
use design::{badge, divider_h, icons, small_action};
use rune::{PopupItem, PopupMenu};
use rune_kit::{
    BadgeVariant, Button, ButtonVariant, ControlSize, IconButtonVariant, TextArea, diff::DiffView,
    shell::SidebarRow,
};

fn worktrees(status: &git::Status, scope: &Scope, p: &Palette, k: &Kit) -> El {
    let mut section = col()
        .w_full()
        .gap(4.0)
        .child(label("Worktrees", 11.5, 640.0, p.ink).px(4.0).py(4.0));
    for tree in status.worktrees.iter().filter(|tree| !tree.primary) {
        let path = tree.path.clone();
        let name = tree
            .branch
            .as_deref()
            .or_else(|| path.file_name().and_then(|name| name.to_str()))
            .unwrap_or("Detached checkout");
        let checkout = Scope {
            project: scope.project.clone(),
            worktree: Some(path.clone()),
        };
        let mut entry = row().w_full().center_y().gap(3.0).child(
            SidebarRow::new(name)
                .height(29.0)
                .selected(scope == &checkout)
                .on_select(move |s: &mut State, _| s.select(checkout.clone()))
                .build(k)
                .help(path.display().to_string())
                .grow(1.0)
                .min_w(0.0),
        );
        if !tree.locked {
            entry = entry.child(small_action(
                k,
                &icons::TRASH,
                "Remove worktree",
                move |s, _| s.dialog = Some(Dialog::new(Form::RemoveWorktree(path.clone()), &[""])),
            ));
        }
        section = section.child(entry);
    }
    section.child(divider_h(k))
}

#[derive(Clone, Copy)]
enum GitAction {
    Fetch,
    StageAll,
}

fn request_git(
    s: &mut State,
    operation: impl FnOnce(&mut Workspace) -> Result<Update> + Send + 'static,
) {
    if s.git_busy {
        return;
    }
    s.git_busy = true;
    let sent = s
        .service
        .as_ref()
        .is_some_and(|service| service.send(Request::Run(Box::new(operation))).is_ok());
    if !sent {
        s.git_busy = false;
        s.notice = Some("The local Orbit workspace is unavailable".into());
    }
}

fn run_git_action(s: &mut State, action: GitAction) {
    let Some(scope) = s.scope.clone() else {
        return;
    };
    request_git(s, move |core| {
        let project = core.store.project(&scope.project)?;
        match action {
            GitAction::Fetch => git::fetch(&project, scope.worktree.as_deref())?,
            GitAction::StageAll => git::stage_all(&project, scope.worktree.as_deref())?,
        }
        core.git(scope)
    });
}

fn git_action_group(
    staged_count: usize,
    unstaged_count: usize,
    conflict_count: usize,
    busy: bool,
    scope: Scope,
    message: String,
    k: &Kit,
) -> El {
    let committing = staged_count > 0;
    let primary = if committing {
        Button::new(if busy { "Working…" } else { "Commit" })
            .icon(&icons::CHECKLIST)
            .variant(ButtonVariant::Submit)
            .control_size(ControlSize::Small)
            .disabled(message.is_empty() || conflict_count > 0 || busy)
            .on_press(move |s: &mut State, _: &mut Tx| {
                let scope = scope.clone();
                let message = message.clone();
                request_git(s, move |core| {
                    let project = core.store.project(&scope.project)?;
                    git::commit(&project, scope.worktree.as_deref(), &message)?;
                    let mut update = core.git(scope)?;
                    update.committed = true;
                    Ok(update)
                });
            })
            .build(k)
            .key("git-commit")
            .grow(1.0)
    } else {
        Button::new(if busy { "Working…" } else { "Stage All" })
            .icon(&icons::PLUS)
            .variant(ButtonVariant::Outline)
            .control_size(ControlSize::Small)
            .disabled(unstaged_count == 0 || conflict_count > 0 || busy)
            .help(if conflict_count > 0 {
                "Resolve conflicted files individually before staging all changes"
            } else {
                "Stage all changed files"
            })
            .on_press(|s: &mut State, _: &mut Tx| run_git_action(s, GitAction::StageAll))
            .build(k)
            .key("git-stage-all")
            .grow(1.0)
    };
    let dropdown = design::icon_control(&icons::CHEVRON_DOWN, "More Git actions")
        .variant(if committing {
            IconButtonVariant::Submit
        } else {
            IconButtonVariant::Outline
        })
        .side(20.0)
        .disabled(busy)
        .on_press(|s: &mut State, tx: &mut Tx| show_git_actions(s, tx))
        .build(k)
        .key("git-action-menu");
    row()
        .key("git-action-group")
        .w_full()
        .center_y()
        .gap(2.0)
        .child(primary)
        .child(dropdown)
}

fn show_git_actions(s: &mut State, tx: &mut Tx) {
    if s.git_busy {
        return;
    }
    let mut menu = PopupMenu::new()
        .item(PopupItem::new("refresh", "Refresh changes").symbol("arrow.clockwise"));
    if s.git.as_ref().is_some_and(|status| status.repository) {
        menu = menu.item(PopupItem::new("fetch", "Fetch from remote").symbol("arrow.down"));
        if !s
            .git
            .as_ref()
            .is_some_and(|status| status.files.iter().any(|file| file.is_conflicted()))
        {
            menu = menu.item(PopupItem::new("stage-all", "Stage all changes").symbol("plus"));
        }
    }
    menu = menu.item(PopupItem::new("reveal", "Reveal project in Finder").symbol("folder"));
    tx.popup_menu(
        menu,
        "git-action-menu",
        |s: &mut State, picked, _| match picked {
            Some("refresh") => s.refresh_git(),
            Some("fetch") => run_git_action(s, GitAction::Fetch),
            Some("stage-all") => run_git_action(s, GitAction::StageAll),
            Some("reveal") => {
                if let Some(path) = s.scope.as_ref().and_then(|scope| {
                    s.data
                        .projects
                        .iter()
                        .find(|project| project.id == scope.project)
                        .map(|project| {
                            scope
                                .worktree
                                .as_deref()
                                .unwrap_or(&project.path)
                                .to_path_buf()
                        })
                }) {
                    match std::process::Command::new("open").arg(path).spawn() {
                        Ok(_) => s.notice = None,
                        Err(error) => s.notice = Some(format!("Cannot reveal project: {error}")),
                    }
                }
            }
            _ => {}
        },
    );
}

fn show_branch_picker(s: &mut State, tx: &mut Tx) {
    let Some(status) = s.git.as_ref() else {
        return;
    };
    let Some(current) = status.branch.as_deref() else {
        return;
    };
    let scope = s.scope.clone();
    let menu = PopupMenu::new().items(status.branches.iter().map(|branch| {
        PopupItem::new(branch.clone(), branch)
            .symbol("arrow.triangle.branch")
            .checked(branch == current)
    }));
    tx.popup_menu(
        menu,
        "git-branch-select",
        move |s: &mut State, picked, _| {
            let Some(branch) = picked.map(str::to_owned) else {
                return;
            };
            let Some(scope) = scope.clone() else {
                return;
            };
            if s.git.as_ref().and_then(|status| status.branch.as_deref()) == Some(&branch) {
                return;
            }
            request_git(s, move |core| {
                let project = core.store.project(&scope.project)?;
                git::switch_branch(&project, scope.worktree.as_deref(), &branch)?;
                core.git(scope)
            });
        },
    );
}

pub(in crate::ui) fn git_drawer(s: &State, p: &Palette, k: &Kit) -> El {
    let mut header = row()
        .center_y()
        .gap(6.0)
        .w_full()
        .child(label("Source Control", 13.0, 640.0, p.ink).grow(1.0));
    if let Some(branch) = s.git.as_ref().and_then(|status| status.branch.as_deref()) {
        header = header.child(
            Button::new(branch)
                .icon(&icons::BRANCH)
                .trailing(rune::icon(&icons::CHEVRON_DOWN, 11.0).color(p.quiet))
                .variant(ButtonVariant::Ghost)
                .control_size(ControlSize::Small)
                .disabled(s.git_busy)
                .on_press(|s: &mut State, tx: &mut Tx| show_branch_picker(s, tx))
                .build(k)
                .key("git-branch-select"),
        );
    }
    header = header.child(small_action(k, &icons::CLOSE, "Close Git panel", |s, _| {
        s.set_git_open(false)
    }));
    let mut content = col()
        .key("git-drawer")
        .w_full()
        .h_full()
        .fill(p.surface)
        .border_sides([0.0, 0.0, 0.0, 1.0], p.rule)
        .gap(8.0)
        .padding(11.0);
    content = content.child(header).child(divider_h(k));
    if let Some((path, _)) = &s.diff {
        content = content.child(
            row()
                .w_full()
                .center_y()
                .gap(6.0)
                .child(small_action(
                    k,
                    &icons::ARROW_LEFT,
                    "Back to changed files",
                    |s, _| s.diff = None,
                ))
                .child(
                    badge(k, path.as_str(), BadgeVariant::Subtle)
                        .help(path)
                        .shrink(),
                ),
        );
        if let Some((_, diff)) = &s.diff
            && s.diff_model.files().is_empty()
        {
            return content.child(scroll("diff-text", label(diff, 11.0, 400.0, p.ink).wrap()));
        }
        return content.child(
            DiffView::new(|s: &State| &s.diff_model, |s: &mut State| &mut s.diff_model)
                .build(s, k)
                .grow(1.0)
                .min_w(0.0)
                .min_h(0.0),
        );
    }
    let mut files = col().w_full().gap(4.0);
    if let (Some(status), Some(scope)) = (&s.git, &s.scope) {
        let staged_count = status
            .files
            .iter()
            .filter(|file| file.has_staged_changes())
            .count();
        let unstaged_count = status
            .files
            .iter()
            .filter(|file| file.unstaged != ' ' || file.staged == '?')
            .count();
        let conflict_count = status
            .files
            .iter()
            .filter(|file| file.is_conflicted())
            .count();
        if !status.repository {
            files = files.child(
                label("This folder is not a Git repository.", 12.0, 440.0, p.quiet)
                    .px(6.0)
                    .py(8.0),
            );
        } else {
            if !status.files.is_empty() && conflict_count > 0 {
                files = files.child(
                    col()
                        .w_full()
                        .gap(3.0)
                        .padding(8.0)
                        .radius(6.0)
                        .fill(p.red.alpha(0.10))
                        .border(1.0, p.red.alpha(0.35))
                        .child(label(
                            format!(
                                "{conflict_count} conflicted file{}",
                                if conflict_count == 1 { "" } else { "s" }
                            ),
                            11.5,
                            650.0,
                            p.red,
                        ))
                        .child(
                            label(
                                "Resolve each file, then stage it to mark the conflict resolved.",
                                10.5,
                                440.0,
                                p.quiet,
                            )
                            .wrap(),
                        ),
                );
            }
            if !status.files.is_empty() {
                let scope_commit = scope.clone();
                let message = s.git_commit_message.text.trim().to_owned();
                files = files.child(
                    col()
                        .w_full()
                        .gap(6.0)
                        .child(
                            TextArea::new(&s.git_commit_message)
                                .label("Commit message")
                                .placeholder("Message")
                                .rows(3)
                                .width(None)
                                .max_height(128.0)
                                .disabled(staged_count == 0 || conflict_count > 0 || s.git_busy)
                                .return_inserts_newline(true)
                                .on_edit(|s: &mut State| &mut s.git_commit_message)
                                .build(k)
                                .key("git-commit-message"),
                        )
                        .child(git_action_group(
                            staged_count,
                            unstaged_count,
                            conflict_count,
                            s.git_busy,
                            scope_commit,
                            message,
                            k,
                        )),
                );
            }
        }
        if status.worktrees.iter().any(|tree| !tree.primary) {
            files = files.child(worktrees(status, scope, p, k));
        }
        for (heading, staged) in [("Staged", true), ("Changes", false)] {
            let changed: Vec<_> = status
                .files
                .iter()
                .filter(|file| {
                    if staged {
                        !matches!(file.staged, ' ' | '?') && !file.is_conflicted()
                    } else {
                        file.unstaged != ' ' || file.staged == '?'
                    }
                })
                .collect();
            if changed.is_empty() {
                continue;
            }
            files = files.child(
                row()
                    .center_y()
                    .gap(6.0)
                    .px(4.0)
                    .py(4.0)
                    .child(label(heading, 11.5, 640.0, p.ink))
                    .child(badge(
                        k,
                        changed.len().to_string(),
                        if staged {
                            BadgeVariant::Success
                        } else {
                            BadgeVariant::Subtle
                        },
                    )),
            );
            for file in changed {
                let scope_view = scope.clone();
                let scope_stage = scope.clone();
                let path_view = file.path.clone();
                let path_stage = file.path.clone();
                let name = file.path.clone();
                let conflicted = file.is_conflicted();
                let includes_unstaged = !staged && file.staged != ' ' && file.staged != '?';
                let mark = if staged { file.staged } else { file.unstaged };
                let ink = match mark {
                    'A' | '?' => p.green,
                    'D' | 'U' => p.red,
                    'M' => p.amber,
                    _ => p.accent,
                };
                files = files.child(
                    row()
                        .w_full()
                        .center_y()
                        .gap(3.0)
                        .child(
                            SidebarRow::new(&name)
                                .height(29.0)
                                .avatar(
                                    label(mark.to_string(), 10.5, 700.0, ink)
                                        .font(rune::TextStyle::new(10.5, 700.0).mono())
                                        .w(18.0)
                                        .center(),
                                )
                                .on_select(move |s: &mut State, _| {
                                    let (scope, path) = (scope_view.clone(), path_view.clone());
                                    s.request(move |core| {
                                        let project = core.store.project(&scope.project)?;
                                        let diff = git::diff(
                                            &project,
                                            scope.worktree.as_deref(),
                                            &path,
                                            staged,
                                        )?;
                                        Ok(Update {
                                            preview: Some((
                                                format!("diff:{staged}:{path}"),
                                                path,
                                                diff,
                                                "diff".into(),
                                                true,
                                            )),
                                            ..Update::default()
                                        })
                                    });
                                })
                                .build(k)
                                .help(name)
                                .grow(1.0)
                                .min_w(0.0),
                        )
                        .child(
                            small_action(
                                k,
                                if staged { &icons::MINUS } else { &icons::PLUS },
                                if conflicted {
                                    "Mark conflict resolved"
                                } else if staged {
                                    "Unstage file"
                                } else {
                                    "Stage entire file"
                                },
                                move |s, _| {
                                    let (scope, path) = (scope_stage.clone(), path_stage.clone());
                                    request_git(s, move |core| {
                                        let project = core.store.project(&scope.project)?;
                                        git::stage(
                                            &project,
                                            scope.worktree.as_deref(),
                                            &path,
                                            staged,
                                        )?;
                                        core.git(scope)
                                    });
                                },
                            )
                            .disabled(s.git_busy)
                            .help(if conflicted {
                                "Resolve the file contents, then stage it to mark it resolved"
                            } else if includes_unstaged {
                                "Stages the entire file, including its current unstaged edits"
                            } else if staged {
                                "Remove this file from the index"
                            } else {
                                "Stage the entire file"
                            }),
                        ),
                );
            }
        }
        if !status.repository {
            files = files.child(
                label("This folder is not a Git checkout.", 12.0, 440.0, p.quiet)
                    .wrap()
                    .px(4.0)
                    .py(12.0),
            );
        } else if status.files.is_empty() {
            let tracking_message = match status.upstream.as_deref() {
                Some(upstream) if status.ahead == 0 && status.behind == 0 => {
                    format!("Nothing ahead of {upstream}")
                }
                Some(upstream) if status.ahead > 0 && status.behind > 0 => format!(
                    "{} ahead · {} behind {upstream}",
                    status.ahead, status.behind
                ),
                Some(upstream) if status.ahead > 0 => format!(
                    "{} commit{} ahead of {upstream}",
                    status.ahead,
                    if status.ahead == 1 { "" } else { "s" }
                ),
                Some(upstream) => format!(
                    "{} commit{} behind {upstream}",
                    status.behind,
                    if status.behind == 1 { "" } else { "s" }
                ),
                None => "No upstream branch".into(),
            };
            files = files.child(
                col()
                    .w_full()
                    .gap(6.0)
                    .px(7.0)
                    .py(15.0)
                    .child(label("No changes", 18.0, 560.0, p.ink))
                    .child(label(tracking_message, 15.0, 440.0, p.quiet)),
            );
        }
    } else {
        files = files.child(
            label("Select a project to see changes.", 12.0, 440.0, p.quiet)
                .px(4.0)
                .py(12.0),
        );
    }
    content.child(scroll("git-files", files))
}
