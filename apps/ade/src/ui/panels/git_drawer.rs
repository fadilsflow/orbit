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

fn committed_files_section(status: &git::Status, scope: &Scope, p: &Palette, k: &Kit) -> El {
    let mut section = col().w_full().gap(4.0).pt(9.0).child(
        row()
            .w_full()
            .center_y()
            .gap(7.0)
            .px(4.0)
            .py(5.0)
            .child(label("COMMITTED", 11.5, 560.0, p.quiet))
            .child(label(
                status.committed_files.len().to_string(),
                11.5,
                440.0,
                p.quiet,
            )),
    );
    for file in &status.committed_files {
        let name = file.path.rsplit('/').next().unwrap_or(&file.path);
        let title = format!("{name} {}", file.path);
        let path = file.path.clone();
        let path_for_preview = path.clone();
        let scope_for_preview = scope.clone();
        let item = row().w_full().center_y().gap(7.0).child(
            SidebarRow::new(title)
                .height(34.0)
                .icon(rune_kit::file_icon(name))
                .title_style(rune::TextStyle::new(12.0, 440.0))
                .trailing(
                    row()
                        .center_y()
                        .gap(5.0)
                        .child(label(format!("+{}", file.additions), 11.0, 440.0, p.green))
                        .child(label(format!("-{}", file.deletions), 11.0, 440.0, p.red))
                        .child(label("M", 11.0, 560.0, p.amber)),
                )
                .on_select(move |s: &mut State, _| {
                    let (scope, path) = (scope_for_preview.clone(), path_for_preview.clone());
                    s.request(move |core| {
                        let project = core.store.project(&scope.project)?;
                        let diff = git::committed_diff(&project, scope.worktree.as_deref(), &path)?;
                        Ok(Update {
                            preview: Some((
                                format!("committed:{path}"),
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
                .grow(1.0)
                .min_w(0.0),
        );
        section = section.child(item.key(format!("git-committed-{}", file.path)));
    }
    section
}

fn tracking_message(status: &git::Status) -> String {
    match status.upstream.as_deref() {
        Some(upstream) if status.ahead == 0 && status.behind == 0 => {
            format!("Nothing ahead of {upstream}")
        }
        Some(upstream) if status.ahead > 0 && status.behind > 0 => {
            format!(
                "{} ahead · {} behind {upstream}",
                status.ahead, status.behind
            )
        }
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
    }
}

fn clean_worktree_summary(status: &git::Status, p: &Palette) -> El {
    col()
        .w_full()
        .gap(6.0)
        .px(7.0)
        .py(15.0)
        .child(label("No changes", 18.0, 560.0, p.ink))
        .child(label(tracking_message(status), 15.0, 440.0, p.quiet))
}

#[derive(Clone, Copy)]
enum GitAction {
    Fetch,
    Push,
    StageAll,
}

struct GitCounts {
    staged: usize,
    unstaged: usize,
    conflicts: usize,
    ahead: usize,
}

fn run_git_action(s: &mut State, action: GitAction) {
    let Some(scope) = s.scope.clone() else {
        return;
    };
    s.request_git(move |core| {
        let project = core.store.project(&scope.project)?;
        match action {
            GitAction::Fetch => git::fetch(&project, scope.worktree.as_deref())?,
            GitAction::Push => git::push(&project, scope.worktree.as_deref())?,
            GitAction::StageAll => git::stage_all(&project, scope.worktree.as_deref())?,
        }
        core.git(scope)
    });
}

fn git_action_group(counts: GitCounts, busy: bool, scope: Scope, message: String, k: &Kit) -> El {
    let GitCounts {
        staged,
        unstaged,
        conflicts,
        ahead,
    } = counts;
    let committing = staged > 0;
    let pushing = !committing && ahead > 0;
    let primary = if committing {
        Button::new(if busy { "Working…" } else { "Commit" })
            .variant(ButtonVariant::Submit)
            .control_size(ControlSize::Small)
            .disabled(message.is_empty() || conflicts > 0 || busy)
            .on_press(move |s: &mut State, _: &mut Tx| {
                let scope = scope.clone();
                let message = message.clone();
                s.request_git(move |core| {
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
    } else if pushing {
        let push_scope = scope.clone();
        Button::new(if busy { "Working…" } else { "Push" })
            .variant(ButtonVariant::Submit)
            .control_size(ControlSize::Small)
            .disabled(busy)
            .on_press(move |s: &mut State, _: &mut Tx| {
                let scope = push_scope.clone();
                s.request_git(move |core| {
                    let project = core.store.project(&scope.project)?;
                    git::push(&project, scope.worktree.as_deref())?;
                    core.git(scope)
                });
            })
            .build(k)
            .key("git-push")
            .grow(1.0)
    } else {
        Button::new(if busy { "Working…" } else { "Stage All" })
            .variant(ButtonVariant::Outline)
            .control_size(ControlSize::Small)
            .disabled(unstaged == 0 || conflicts > 0 || busy)
            .help(if conflicts > 0 {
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
        .variant(if committing || pushing {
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
        if s.git.as_ref().is_some_and(|status| status.ahead > 0) {
            menu = menu.item(PopupItem::new("push", "Push commits").symbol("arrow.up"));
        }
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
            Some("push") => run_git_action(s, GitAction::Push),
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
            s.request_git(move |core| {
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
            if status.files.is_empty() {
                files = files.child(clean_worktree_summary(status, p));
            }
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
            if !status.files.is_empty() || status.ahead > 0 {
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
                            GitCounts {
                                staged: staged_count,
                                unstaged: unstaged_count,
                                conflicts: conflict_count,
                                ahead: status.ahead,
                            },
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
                    .child(label(heading.to_uppercase(), 11.5, 560.0, p.quiet))
                    .child(label(changed.len().to_string(), 11.5, 440.0, p.quiet)),
            );
            for file in changed {
                let scope_view = scope.clone();
                let scope_stage = scope.clone();
                let path_view = file.path.clone();
                let path_stage = file.path.clone();
                let name = file
                    .path
                    .rsplit('/')
                    .next()
                    .unwrap_or(&file.path)
                    .to_owned();
                let title = format!("{name} {}", file.path);
                let conflicted = file.is_conflicted();
                let includes_unstaged = !staged && file.staged != ' ' && file.staged != '?';
                let hover_key = format!("{}:{name}", if staged { "staged" } else { "changes" });
                let is_hovered = s.hovered_git_file.as_deref() == Some(hover_key.as_str());
                let mark = if staged { file.staged } else { file.unstaged };
                let (additions, deletions) = if staged {
                    (file.staged_additions, file.staged_deletions)
                } else {
                    (file.unstaged_additions, file.unstaged_deletions)
                };
                let hover_key_for_event = hover_key.clone();
                let mut file_row = row()
                    .key(format!("git-file-row-{hover_key}"))
                    .w_full()
                    .center_y()
                    .gap(3.0)
                    .hover_fill(p.hover)
                    .on_hover_change(move |s: &mut State, hovered, _| {
                        if hovered {
                            s.hovered_git_file = Some(hover_key_for_event.clone());
                        } else if s.hovered_git_file.as_deref()
                            == Some(hover_key_for_event.as_str())
                        {
                            s.hovered_git_file = None;
                        }
                    })
                    .child(
                        SidebarRow::new(title)
                            .height(29.0)
                            .icon(rune_kit::file_icon(&name))
                            .title_style(rune::TextStyle::new(12.0, 440.0))
                            .trailing({
                                let mut trailing = row()
                                    .center_y()
                                    .gap(5.0)
                                    .child(label(format!("+{additions}"), 11.0, 440.0, p.green))
                                    .child(label(format!("-{deletions}"), 11.0, 440.0, p.red));
                                if !is_hovered {
                                    trailing = trailing.child(label(
                                        mark.to_string(),
                                        11.0,
                                        560.0,
                                        p.amber,
                                    ));
                                }
                                trailing
                            })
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
                            .help(&file.path)
                            .grow(1.0)
                            .min_w(0.0),
                    );
                if is_hovered {
                    if !staged && !conflicted {
                        let discard_path = file.path.clone();
                        file_row = file_row.child(small_action(
                            k,
                            &icons::OUTLINE_UNDO,
                            "Discard file changes",
                            move |s, _| {
                                s.dialog = Some(Dialog::new(
                                    Form::DiscardGitFile(discard_path.clone()),
                                    &[""],
                                ));
                            },
                        ));
                    }
                    file_row = file_row.child(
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
                                s.request_git(move |core| {
                                    let project = core.store.project(&scope.project)?;
                                    git::stage(&project, scope.worktree.as_deref(), &path, staged)?;
                                    core.git(scope)
                                });
                            },
                        )
                        .key(format!("git-stage-{hover_key}"))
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
                    );
                }
                files = files.child(file_row);
            }
        }
        if !status.committed_files.is_empty() {
            files = files.child(committed_files_section(status, scope, p, k));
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
