use std::path::Path;

use super::*;
use design::{badge, divider_h, icon_control, icons, search_field, small_action};
use rune_kit::{BadgeVariant, shell::SidebarRow};

pub(in crate::ui) fn activity_rail(s: &State, p: &Palette, k: &Kit) -> El {
    let selected = s.git_is_open().then_some(s.inspector_panel);
    let mut rail = col()
        .key("inspector-rail")
        .w(48.0)
        .h_full()
        .gap(3.0)
        .pt(7.0)
        .pl(2.0)
        .pr(8.0)
        .fill(p.surface)
        .border_sides([0.0, 1.0, 0.0, 0.0], p.rule);
    for (panel, glyph, title) in [
        (InspectorPanel::Explorer, &icons::FOLDER, "Explorer"),
        (InspectorPanel::Git, &icons::BRANCH, "Git changes"),
        (InspectorPanel::Tasks, &icons::CHECKLIST, "Tasks"),
    ] {
        let button = icon_control(glyph, title)
            .side(38.0)
            .pressed(selected == Some(panel))
            .on_press(move |s: &mut State, _: &mut Tx| {
                let is_current = s.inspector_panel == panel;
                s.inspector_panel = panel;
                if panel == InspectorPanel::Git {
                    s.refresh_git();
                }
                s.set_git_open(!is_current || !s.git_is_open());
            })
            .build(k)
            .key(format!("inspector-{panel:?}"));
        rail = rail.child(button);
    }
    rail
}

pub(in crate::ui) fn inspector(s: &State, p: &Palette, k: &Kit) -> El {
    match s.inspector_panel {
        InspectorPanel::Explorer => explorer(s, p, k),
        InspectorPanel::Git => git_drawer(s, p, k),
        InspectorPanel::Tasks => task_inspector(s, p, k),
    }
}

fn explorer(s: &State, p: &Palette, k: &Kit) -> El {
    let Some(scope) = &s.scope else {
        return inspector_empty("Select a project to browse files.", p);
    };
    let Some(project) = s
        .data
        .projects
        .iter()
        .find(|project| project.id == scope.project)
    else {
        return inspector_empty("The selected project is unavailable.", p);
    };
    let root = scope.worktree.as_deref().unwrap_or(&project.path);
    let root = match root.canonicalize() {
        Ok(root) => root,
        Err(error) => return inspector_empty(&format!("Cannot open project folder: {error}"), p),
    };
    let query = s.explorer_search.text.trim().to_lowercase();
    let body = match explorer_tree(&root, &root, 0, &query, s, p, k) {
        Ok(body) => body,
        Err(error) => return inspector_empty(&format!("Cannot read project files: {error}"), p),
    };
    let root_name = root
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("Project");
    col()
        .key("explorer-panel")
        .w_full()
        .h_full()
        .gap(7.0)
        .padding(10.0)
        .fill(p.surface)
        .border_sides([0.0, 0.0, 0.0, 1.0], p.rule)
        .child(inspector_header("Explorer", root_name, k, p))
        .child(
            search_field(k, "Filter files…", &s.explorer_search, |s| {
                &mut s.explorer_search
            })
            .key("explorer-search"),
        )
        .child(divider_h(k))
        .child(scroll("explorer-files", body).grow(1.0).min_h(0.0))
}

fn explorer_tree(
    root: &Path,
    directory: &Path,
    depth: usize,
    query: &str,
    state: &State,
    palette: &Palette,
    kit: &Kit,
) -> anyhow::Result<El> {
    let mut entries = std::fs::read_dir(directory)?.collect::<std::io::Result<Vec<_>>>()?;
    entries.sort_by_key(|entry| {
        let is_file = !entry.file_type().is_ok_and(|kind| kind.is_dir());
        (is_file, entry.file_name().to_string_lossy().to_lowercase())
    });
    let mut tree = col().w_full().gap(1.0);
    for entry in entries {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !query.is_empty() && !name.to_lowercase().contains(query) {
            continue;
        }
        let path = entry.path();
        let is_directory = entry.file_type()?.is_dir();
        let expanded = state.explorer_expanded.contains(&path);
        let git_mark = state.git.as_ref().and_then(|status| {
            let relative = path.strip_prefix(root).ok()?.to_str()?;
            status
                .files
                .iter()
                .find(|file| file.path == relative)
                .map(|file| {
                    if file.staged != ' ' && file.staged != '?' {
                        file.staged
                    } else if file.unstaged != ' ' {
                        file.unstaged
                    } else {
                        '?'
                    }
                })
        });
        let color = match git_mark {
            Some('A' | '?') => palette.green,
            Some('D' | 'U') => palette.red,
            Some('M') => palette.amber,
            _ if is_directory => palette.accent,
            _ => palette.quiet,
        };
        let row_path = path.clone();
        let mut entry_row = SidebarRow::new(&name)
            .height(28.0)
            .depth(depth.min(u8::MAX as usize) as u8)
            .trailing(
                git_mark
                    .map(|mark| label(mark.to_string(), 10.5, 680.0, color).w(16.0).center())
                    .unwrap_or_else(el),
            )
            .selected(state.active_file_tab.as_deref() == Some(&format!("file:{}", path.display())))
            .on_select(move |state: &mut State, _| {
                if is_directory {
                    if !state.explorer_expanded.remove(&row_path) {
                        state.explorer_expanded.insert(row_path.clone());
                    }
                } else {
                    state.open_file(row_path.clone());
                }
            });
        if is_directory {
            entry_row = entry_row.avatar(design::mark(
                if expanded {
                    &icons::CHEVRON_DOWN
                } else {
                    &icons::CHEVRON_RIGHT
                },
                palette.faint,
            ));
        } else {
            entry_row = entry_row.icon(rune_kit::file_icon(&name));
        }
        let entry_row = entry_row
            .build(kit)
            .expanded(expanded)
            .key(format!("explorer-entry-{}", path.display()))
            .help(if is_directory {
                "Expand or collapse folder"
            } else {
                "Open read-only tab"
            });
        tree = tree.child(entry_row);
        if is_directory && expanded {
            tree = tree.child(explorer_tree(
                root,
                &path,
                depth + 1,
                query,
                state,
                palette,
                kit,
            )?);
        }
    }
    Ok(tree)
}

fn task_inspector(s: &State, p: &Palette, k: &Kit) -> El {
    let mut panel = col()
        .key("task-inspector")
        .w_full()
        .h_full()
        .gap(8.0)
        .padding(10.0)
        .fill(p.surface)
        .border_sides([0.0, 0.0, 0.0, 1.0], p.rule)
        .child(inspector_header("Tasks", "Project work", k, p))
        .child(divider_h(k));
    let Some(scope) = &s.scope else {
        return panel.child(
            label("Select a project to view its tasks.", 12.0, 440.0, p.quiet)
                .wrap()
                .py(12.0),
        );
    };
    let tasks: Vec<_> = s
        .data
        .tasks
        .iter()
        .filter(|task| task.project_id == scope.project)
        .collect();
    if tasks.is_empty() {
        panel = panel.child(label("No tasks in this project yet.", 12.0, 440.0, p.quiet).py(10.0));
    } else {
        let mut list = col().w_full().gap(3.0);
        for task in tasks.iter().take(40) {
            let id = task.id.clone();
            let selected = s.current_task.as_deref() == Some(task.id.as_str());
            list = list.child(
                SidebarRow::new(&task.title)
                    .height(34.0)
                    .avatar(label(
                        "•",
                        14.0,
                        700.0,
                        if task.blocked { p.red } else { p.accent },
                    ))
                    .trailing(badge(
                        k,
                        &task.status,
                        if task.blocked {
                            BadgeVariant::Danger
                        } else {
                            BadgeVariant::Subtle
                        },
                    ))
                    .selected(selected)
                    .on_select(move |s: &mut State, _| {
                        s.set_view(View::Tasks);
                        tasks::select_task(s, id.clone());
                    })
                    .build(k)
                    .key(format!("inspector-task-{}", task.id))
                    .help(task.id.clone()),
            );
        }
        panel = panel.child(scroll("inspector-task-list", list).grow(1.0).min_h(0.0));
    }
    panel.child(divider_h(k)).child(
        small_action(
            k,
            &icons::ARROW_RIGHT,
            "Open full task workspace",
            |s, _| s.set_view(View::Tasks),
        )
        .key("open-task-workspace"),
    )
}

fn inspector_header(title: &str, subtitle: &str, k: &Kit, p: &Palette) -> El {
    row()
        .w_full()
        .center_y()
        .gap(6.0)
        .child(label(title, 13.0, 640.0, p.ink_bright).grow(1.0))
        .child(
            label(subtitle, 10.5, 450.0, p.faint)
                .truncate()
                .max_w(140.0),
        )
        .child(small_action(k, &icons::CLOSE, "Close inspector", |s, _| {
            s.set_git_open(false)
        }))
}

fn inspector_empty(message: &str, p: &Palette) -> El {
    col()
        .w_full()
        .h_full()
        .padding(14.0)
        .gap(8.0)
        .fill(p.surface)
        .child(label("Explorer", 13.0, 640.0, p.ink_bright))
        .child(label(message, 12.0, 440.0, p.quiet).wrap())
}
