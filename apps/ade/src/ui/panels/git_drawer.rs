use super::*;
use design::{badge, divider_h, icons, small_action};
use rune_kit::{BadgeVariant, diff::DiffView, shell::SidebarRow};

fn worktrees(status: &git::Status, scope: &Scope, p: &Palette, k: &Kit) -> El {
    let mut section = col()
        .w_full()
        .gap(4.0)
        .child(label("Worktrees", 11.5, 640.0, p.ink).px(4.0).py(4.0));
    for tree in &status.worktrees {
        let path = tree.path.clone();
        let name = if tree.primary {
            "Main checkout"
        } else {
            tree.branch
                .as_deref()
                .or_else(|| path.file_name().and_then(|name| name.to_str()))
                .unwrap_or("Detached checkout")
        };
        let checkout = Scope {
            project: scope.project.clone(),
            worktree: (!tree.primary).then(|| path.clone()),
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
        if !tree.primary && !tree.locked {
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

pub(in crate::ui) fn git_drawer(s: &State, p: &Palette, k: &Kit) -> El {
    let mut content = col()
        .key("git-drawer")
        .w(288.0)
        .min_w(200.0)
        .max_w_frac(0.36)
        .h_full()
        .fill(p.surface)
        .border_sides([0.0, 0.0, 0.0, 1.0], p.rule)
        .gap(8.0)
        .padding(11.0);
    content = content
        .child(
            row()
                .center_y()
                .gap(5.0)
                .w_full()
                .child(design::mark(&icons::BRANCH, p.accent))
                .child(label("Git changes", 13.0, 640.0, p.ink).grow(1.0))
                .child(small_action(
                    k,
                    &icons::REFRESH,
                    "Refresh Git changes",
                    |s, _| s.refresh_git(),
                ))
                .child(small_action(k, &icons::CLOSE, "Close Git", |s, _| {
                    s.preferences(|prefs| prefs.git_open = false)
                })),
        )
        .child(divider_h(k));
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
        return content.w(500.0).child(
            DiffView::new(|s: &State| &s.diff_model, |s: &mut State| &mut s.diff_model)
                .build(s, k)
                .grow(1.0)
                .min_h(0.0),
        );
    }
    let mut files = col().w_full().gap(4.0);
    if let (Some(status), Some(scope)) = (&s.git, &s.scope) {
        if !status.worktrees.is_empty() {
            files = files.child(worktrees(status, scope, p, k));
        }
        for (heading, staged) in [("Staged", true), ("Changes", false)] {
            let changed: Vec<_> = status
                .files
                .iter()
                .filter(|file| {
                    if staged {
                        !matches!(file.staged, ' ' | '?')
                    } else {
                        file.unstaged != ' '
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
                                            diff: Some((path, diff)),
                                            ..Update::default()
                                        })
                                    });
                                })
                                .build(k)
                                .help(name)
                                .grow(1.0)
                                .min_w(0.0),
                        )
                        .child(small_action(
                            k,
                            if staged { &icons::MINUS } else { &icons::PLUS },
                            if staged { "Unstage file" } else { "Stage file" },
                            move |s, _| {
                                let (scope, path) = (scope_stage.clone(), path_stage.clone());
                                s.request(move |core| {
                                    let project = core.store.project(&scope.project)?;
                                    git::stage(&project, scope.worktree.as_deref(), &path, staged)?;
                                    core.git(scope)
                                });
                            },
                        )),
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
            files = files.child(
                col()
                    .w_full()
                    .py(36.0)
                    .items_center()
                    .gap(8.0)
                    .child(rune::icon(&icons::CIRCLE_CHECK, 22.0).color(p.green))
                    .child(label("Working tree clean", 12.5, 520.0, p.quiet)),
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
