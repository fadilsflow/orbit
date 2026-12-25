mod menu;

use std::{rc::Rc, sync::Arc};

use rune::{
    Color, El, GridRow, Ime, Key, KeyEvent, Phase, PopupItem, PopupMenu, TextStyle, Tx, col, el,
    grid, row,
};

use super::*;
use crate::{domain::AgentState, layout::Node};
use anomaly_rune_ui::{StatusPill, Tone};
use design::{
    button, divider_v, icon_control, icons, keycaps, mark, primary, provider_glyph, small_action,
};
use rune_kit::{CodeView, diff::DiffView};

use menu::pane_session_menu;
pub(super) use menu::sidebar_session_menu;

const TERMINAL_PADDING: f32 = 12.0;
static RESTORE_PANE: rune::Icon = rune::Icon {
    name: "orbit-pane-restore",
    view: 16.0,
    body: r#"<path d="M6 4.5H4.5V6M10 4.5H11.5V6M11.5 10V11.5H10M6 11.5H4.5V10" stroke="currentColor" stroke-linecap="square"/>"#,
};

pub(super) struct Painted {
    style: TextStyle,
    dark: bool,
    background: Color,
    rows: Vec<(Arc<Vec<vt100::Cell>>, Rc<GridRow>)>,
}

#[derive(Clone)]
pub(super) struct Selection {
    id: String,
    start: (u16, u16),
    end: (u16, u16),
}

#[derive(Clone)]
struct PaneDrag(String);

#[derive(Clone)]
struct TabDrag(String);

fn clip(element: El) -> El {
    element.clip_fade(0.0, 0.0, 0.0, 0.0)
}

/// Terminal tabs rendered directly inside the unified 38px main header (exact Orca layout).
pub(super) fn header_tabs(s: &State, p: Paint, layer: &mut Vec<El>) -> El {
    let tabs = s.layout.all_tabs();
    let has_tabs = !tabs.is_empty() || !s.file_tabs.is_empty();
    let mut strip = row().key("terminal-tabs").h_full().center_y().gap(4.0);
    if !tabs.is_empty() {
        for tab in tabs {
            let id = tab.id.clone();
            let focused = tab.focus.as_deref().or_else(|| tab.root.ids().next());
            let session =
                focused.and_then(|id| s.data.sessions.iter().find(|session| session.id == id));
            let name = tab
                .title
                .as_deref()
                .or_else(|| session.map(|session| session.title.as_str()))
                .unwrap_or("Terminal");
            let selected = s.active_file_tab.is_none()
                && s.layout
                    .tabs
                    .as_ref()
                    .is_none_or(|tabs| tabs.active_id == id);
            let selected_id = id.clone();
            let tab_drop = id.clone();
            let pane_drop = focused.map(str::to_owned);
            let rename = name.to_owned();
            let rename_id = id.clone();
            let close_id = id.clone();
            let close_label = format!("Close tab {name}");
            let pane_count = tab.root.ids().count();
            let provider = session
                .map(|session| provider_name(s, session))
                .unwrap_or("shell");
            let title = row()
                .center_y()
                .gap(6.0)
                .min_w(0.0)
                .shrink()
                .child(provider_mark(
                    provider,
                    if selected {
                        p.k.c.text_strong
                    } else {
                        p.muted()
                    },
                ))
                .child(
                    label(
                        name,
                        13.0,
                        if selected { 580.0 } else { 460.0 },
                        if selected {
                            p.k.c.text_strong
                        } else {
                            p.muted()
                        },
                    )
                    .truncate()
                    .shrink(),
                );
            let mut content = row()
                .center_y()
                .gap(6.0)
                .h_full()
                .min_w(0.0)
                .shrink()
                .pl(9.0)
                .pr(1.0)
                .child(title);
            if pane_count > 1 {
                content = content.child(
                    StatusPill::new(pane_count.to_string())
                        .tone(Tone::Muted)
                        .compact(true)
                        .build(p),
                );
            }
            let select = rune_kit::headless::Button::new(content)
                .label(name)
                .pressed(selected)
                .press_on_return(true)
                .on_press(move |s: &mut State, tx: &mut Tx| s.choose_tab(&selected_id, tx))
                .build()
                .role("tab")
                .a11y_selected(selected)
                .key(format!("tab-select-{id}"))
                .drag_payload(TabDrag(id.clone()));
            let close = icon_control(&icons::CLOSE, &close_label)
                .side(20.0)
                .on_press(move |s: &mut State, _tx: &mut Tx| s.close_tab(&close_id))
                .build(p.k)
                .key(format!("tab-close-{id}"));
            let close = if selected {
                close
            } else {
                close.group_opacity(0.0, 1.0)
            };
            strip = strip.child(
                row()
                    .key(format!("tab-{id}"))
                    .center_y()
                    .gap(2.0)
                    .h(p.m.row_h_compact)
                    .min_w(54.0)
                    .max_w(220.0)
                    .pr(2.0)
                    .radius(p.m.radii.sm)
                    .fill(if selected {
                        p.k.c.layer_03
                    } else {
                        Color::TRANSPARENT
                    })
                    .hover_fill(if selected {
                        p.k.c.layer_03
                    } else {
                        p.k.c.hover
                    })
                    .border(
                        1.0,
                        if selected {
                            Color::srgb(if p.dark() { 0x3c3c3c } else { 0xd0d4dc })
                        } else {
                            Color::TRANSPARENT
                        },
                    )
                    .hover_group()
                    .on_secondary_press(move |s: &mut State, point, tx| {
                        let id = rename_id.clone();
                        let name = rename.clone();
                        let menu = PopupMenu::new()
                            .item(PopupItem::new("rename", "Rename tab").symbol("pencil"))
                            .separator()
                            .item(
                                PopupItem::new("worktree", "New worktree…")
                                    .symbol("folder.badge.plus"),
                            )
                            .item(
                                PopupItem::new("close-exited", "Close exited panes")
                                    .symbol("xmark.circle"),
                            )
                            .separator()
                            .item(
                                PopupItem::new("tab+", "Increase tab text")
                                    .symbol("plus.magnifyingglass"),
                            )
                            .item(
                                PopupItem::new("tab-", "Decrease tab text")
                                    .symbol("minus.magnifyingglass"),
                            )
                            .item(
                                PopupItem::new("global+", "Increase terminal text")
                                    .symbol("textformat.size.larger"),
                            )
                            .item(
                                PopupItem::new("global-", "Decrease terminal text")
                                    .symbol("textformat.size.smaller"),
                            )
                            .item(
                                PopupItem::new("reset", "Reset terminal zoom")
                                    .symbol("arrow.counterclockwise"),
                            );
                        tx.popup_menu(menu, point, move |s: &mut State, picked, tx| match picked {
                            Some("rename") => {
                                s.choose_tab(&id, tx);
                                s.dialog = Some(Dialog::new(Form::RenameTab, &[&name]));
                            }
                            Some("worktree") => {
                                s.dialog = Some(Dialog::new(Form::Worktree, &["", "HEAD"]))
                            }
                            Some("close-exited") => {
                                if let Some(scope) = s.scope.clone() {
                                    s.request(move |core| core.close_exited(scope));
                                }
                            }
                            Some("tab+" | "tab-") => {
                                s.choose_tab(&id, tx);
                                *s.tab_zoom.entry(id.clone()).or_default() +=
                                    if picked == Some("tab+") { 1.0 } else { -1.0 };
                            }
                            Some("global+") => s.page_zoom += 1.0,
                            Some("global-") => s.page_zoom -= 1.0,
                            Some("reset") => {
                                s.page_zoom = 0.0;
                                s.tab_zoom.clear();
                                s.pane_zoom.clear();
                            }
                            _ => {}
                        });
                        let _ = s;
                    })
                    .on_payload_drop_as(move |s: &mut State, source: &TabDrag, _, _| {
                        s.layout.reorder_tab(&source.0, &tab_drop);
                        s.save_layout();
                    })
                    .on_payload_drop_as(move |s: &mut State, source: &PaneDrag, _, tx| {
                        if let Some(target) = &pane_drop {
                            s.layout.move_pane(
                                &source.0,
                                target,
                                Some((Direction::Horizontal, false)),
                            );
                            s.save_layout();
                            tx.focus(format!("terminal-{}", source.0), false);
                        }
                    })
                    .child(select)
                    .child(close),
            );
        }
    }
    let mut strip = add_file_tabs(strip, s, p);
    if has_tabs {
        let plus_key = "new-terminal-tab";
        let plus_button = icon_control(&icons::PLUS, "New session")
            .side(24.0)
            .build(p.k)
            .key(plus_key);
        let project = s.scope.as_ref().map(|scope| scope.project.clone());
        strip = strip.child(launch_menu::quick_launch_trigger(
            s,
            project,
            p,
            plus_key,
            plus_button,
            layer,
        ));
    }
    row()
        .key("terminal-tab-bar")
        .role("tablist")
        .label("Terminal tabs")
        .w_full()
        .h_full()
        .center_y()
        .gap(2.0)
        .child(
            row()
                .key("terminal-tab-scroll")
                .min_w(0.0)
                .shrink()
                .h_full()
                .center_y()
                .scroll_x()
                .scroll_edge_fade(8.0)
                .child(strip),
        )
        .child(el().key("terminal-tab-spacer").grow(1.0))
}

fn add_file_tabs(mut strip: El, s: &State, p: Paint) -> El {
    for tab in &s.file_tabs {
        let id = tab.id.clone();
        let close_id = id.clone();
        let preview = tab.content.clone();
        let is_diff = tab.diff;
        let selected = s.active_file_tab.as_deref() == Some(tab.id.as_str());
        let content = row()
            .center_y()
            .gap(6.0)
            .h_full()
            .pl(9.0)
            .pr(2.0)
            .child(mark(
                if tab.diff {
                    &icons::BRANCH
                } else {
                    rune_kit::file_icon(&tab.title)
                },
                if selected {
                    p.k.c.text_strong
                } else {
                    p.muted()
                },
            ))
            .child(
                label(
                    &tab.title,
                    13.0,
                    if selected { 580.0 } else { 460.0 },
                    if selected {
                        p.k.c.text_strong
                    } else {
                        p.muted()
                    },
                )
                .truncate()
                .max_w(150.0),
            );
        strip = strip.child(
            row()
                .key(format!("workspace-file-tab-{}", tab.id))
                .center_y()
                .gap(2.0)
                .h(p.m.row_h_compact)
                .max_w(220.0)
                .pr(2.0)
                .radius(p.m.radii.sm)
                .fill(if selected {
                    p.k.c.layer_03
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(if selected {
                    p.k.c.layer_03
                } else {
                    p.k.c.hover
                })
                .hover_group()
                .child(
                    rune_kit::headless::Button::new(content)
                        .label(&tab.title)
                        .pressed(selected)
                        .press_on_return(true)
                        .on_press(move |s: &mut State| {
                            s.active_file_tab = Some(id.clone());
                            if is_diff {
                                s.diff_model.set_files(rune_kit::diff::parse(&preview));
                            }
                        })
                        .build()
                        .role("tab")
                        .a11y_selected(selected)
                        .key(format!("file-tab-select-{}", tab.id)),
                )
                .child(
                    icon_control(&icons::CLOSE, &format!("Close {}", tab.title))
                        .side(20.0)
                        .on_press(move |s: &mut State, _: &mut Tx| s.close_file_tab(&close_id))
                        .build(p.k),
                ),
        );
    }
    strip
}

pub(super) fn workspace(s: &State, p: Paint) -> El {
    let content = if let Some(tab) = s
        .active_file_tab
        .as_ref()
        .and_then(|id| s.file_tabs.iter().find(|tab| &tab.id == id))
    {
        file_workspace(tab, s, p)
    } else if let Some(id) = &s.maximized {
        pane(s, p, id)
    } else if let Some(root) = &s.layout.root {
        node(s, p, root)
    } else {
        empty_workspace(s, p)
    }
    .key("terminal-content");
    let body = row()
        .key("terminal-body")
        .grow(1.0)
        .min_h(0.0)
        .min_w(0.0)
        .child(content.grow(1.0).min_w(0.0).min_h(0.0));
    col()
        .key("terminal-workspace")
        .grow(1.0)
        .min_h(0.0)
        .min_w(0.0)
        .w_full()
        .child(body)
        .child(status_bar(s, p))
}

fn file_workspace(tab: &FileTab, s: &State, p: Paint) -> El {
    let title = row()
        .key("file-preview-path")
        .w_full()
        .h(p.m.row_h)
        .center_y()
        .gap(7.0)
        .px(p.m.row_px)
        .fill(p.k.c.bg_base)
        .border_sides([0.0, 0.0, 1.0, 0.0], p.k.c.border_muted)
        .child(label("orbit", 13.0, 500.0, p.muted()))
        .child(label("›", 13.0, 500.0, p.faint()))
        .child(mark(
            if tab.diff {
                &icons::BRANCH
            } else {
                rune_kit::file_icon(&tab.title)
            },
            p.muted(),
        ))
        .child(
            label(&tab.title, 13.0, 560.0, p.k.c.text_strong)
                .grow(1.0)
                .truncate(),
        )
        .child(label(
            if tab.diff {
                "Working tree diff"
            } else {
                "Read-only preview"
            },
            11.0,
            450.0,
            p.faint(),
        ));
    let content = if tab.diff {
        DiffView::new(|s: &State| &s.diff_model, |s: &mut State| &mut s.diff_model)
            .build(s, p.k)
            .grow(1.0)
            .min_w(0.0)
            .min_h(0.0)
    } else {
        CodeView::new(&tab.content)
            .language(&tab.language)
            .build(p.k)
            .grow(1.0)
            .min_w(0.0)
            .min_h(0.0)
    };
    col()
        .key("file-preview-workspace")
        .w_full()
        .h_full()
        .min_h(0.0)
        .fill(p.k.c.bg_base)
        .child(title)
        .child(content)
}

fn empty_workspace(s: &State, p: Paint) -> El {
    let open = s.scope.is_some();
    let title = if !s.ready {
        "Opening workspace…"
    } else if open {
        "Start a session"
    } else {
        "Open a project folder"
    };
    let description = if !s.ready {
        "Reading projects, sessions, and layouts from the local Orbit database."
    } else if open {
        "Start a shell or an Agent Session in the selected project. Your terminal history stays local."
    } else {
        "Choose a project folder to register it and start terminal sessions."
    };
    let mut empty = anomaly_rune_ui::EmptyState::new("workspace-empty", &design::ORBIT_MARK, title)
        .description(description);
    if s.ready {
        let actions = if open {
            col()
                .items_center()
                .gap(14.0)
                .child(
                    row()
                        .center_y()
                        .gap(8.0)
                        .child(
                            primary(p, "New shell", |s, _| {
                                s.launch(Launch {
                                    preset: "shell".into(),
                                    ..Launch::default()
                                })
                            })
                            .key("empty-new-shell"),
                        )
                        .child(design::outline_button(p, "Launch agent…", |s, tx| {
                            s.open_palette(tx)
                        })),
                )
                .child(
                    row()
                        .center_y()
                        .gap(12.0)
                        .child(
                            row()
                                .center_y()
                                .gap(5.0)
                                .child(keycaps(p, "Mod+T"))
                                .child(label("Shell", 11.0, 480.0, p.faint())),
                        )
                        .child(
                            row()
                                .center_y()
                                .gap(5.0)
                                .child(keycaps(p, "Mod+K"))
                                .child(label("Commands", 11.0, 480.0, p.faint())),
                        )
                        .child(
                            row()
                                .center_y()
                                .gap(5.0)
                                .child(keycaps(p, "Mod+D"))
                                .child(label("Split", 11.0, 480.0, p.faint())),
                        ),
                )
        } else {
            row().center_y().child(
                primary(p, "Open Folder…", super::dialogs::open_folder).key("empty-open-folder"),
            )
        };
        empty = empty.action(actions);
    }
    col()
        .key("workspace-empty-shell")
        .grow(1.0)
        .w_full()
        .h_full()
        .min_h(0.0)
        .center()
        .child(empty.build(p).max_w(p.m.content_max))
}

fn status_bar(s: &State, p: Paint) -> El {
    let focused = s.layout.focus.as_deref();
    let session = focused.and_then(|id| s.data.sessions.iter().find(|session| session.id == id));
    let live = s
        .data
        .sessions
        .iter()
        .filter(|session| session.status == "running")
        .count();
    let mut bar = row()
        .key("terminal-status-bar")
        .w_full()
        .h(p.m.row_h_compact)
        .center_y()
        .gap(7.0)
        .px(12.0)
        .fill(p.k.c.bg_deep)
        .border_sides([1.0, 0.0, 0.0, 0.0], p.k.c.border_muted)
        .child(
            el().key("status-live-dot")
                .size(6.0, 6.0)
                .radius(3.0)
                .fill(if live > 0 { p.success() } else { p.faint() })
                .a11y_hidden(),
        )
        .child(label(format!("{live} live"), 11.0, 500.0, p.muted()).key("status-live-count"));
    if let Some(branch) = s.git.as_ref().and_then(|git| git.branch.as_deref()) {
        bar = bar.child(divider_v(p).key("status-branch-sep")).child(
            row()
                .key("status-branch")
                .center_y()
                .gap(4.0)
                .child(rune::icon(&icons::BRANCH, 11.5).color(p.faint()))
                .child(
                    label(branch, 11.0, 480.0, p.muted())
                        .truncate()
                        .max_w(160.0),
                ),
        );
    }
    bar = bar.child(el().key("status-spacer").grow(1.0));
    if let Some(session) = session {
        let name = session
            .cwd
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("/");
        bar = bar.child(
            row()
                .key("status-cwd")
                .center_y()
                .gap(4.0)
                .min_w(0.0)
                .shrink()
                .child(rune::icon(&icons::FOLDER, 11.5).color(p.faint()))
                .child(
                    label(name, 11.0, 480.0, p.muted())
                        .truncate()
                        .shrink()
                        .help(session.cwd.display().to_string()),
                ),
        );
    }
    if let Some(id) = focused
        && let Some(frame) = s.frames.get(id)
    {
        if frame.scroll > 0 {
            let session = id.to_owned();
            bar = bar.child(divider_v(p).key("status-scroll-sep")).child(
                button(
                    p,
                    format!("{} lines back  ↓", frame.scroll),
                    move |s, _| {
                        let session = session.clone();
                        s.request(move |core| core.scroll(&session, isize::MIN));
                    },
                )
                .h(22.0)
                .label("Return to latest terminal output")
                .key("terminal-scroll-bottom"),
            );
        }
        bar = bar.child(divider_v(p).key("status-dim-sep")).child(
            label(
                format!("{} × {}", frame.cols, frame.rows.len()),
                11.0,
                500.0,
                p.faint(),
            )
            .key("status-dimensions")
            .font(TextStyle::new(11.0, 500.0).mono())
            .help(format!("{} lines in scrollback", frame.history)),
        );
    }
    bar = bar.child(divider_v(p).key("status-cmd-sep")).child(
        row()
            .key("status-commands")
            .center_y()
            .gap(4.0)
            .child(keycaps(p, "Mod+K"))
            .child(label("Commands", 11.0, 480.0, p.faint())),
    );
    bar
}

pub(super) fn provider_name<'a>(s: &'a State, session: &'a crate::domain::Session) -> &'a str {
    s.agents
        .get(&session.id)
        .map(|(name, _)| name.as_str())
        .or(session.native_provider.as_deref())
        .unwrap_or(&session.preset)
}

pub(super) fn provider_mark(name: &str, color: Color) -> El {
    mark(provider_glyph(name), color)
}

pub(super) fn tab_title(s: &State) -> String {
    s.layout
        .tabs
        .as_ref()
        .and_then(|tabs| tabs.active_title.clone())
        .or_else(|| {
            s.layout.focus.as_ref().and_then(|id| {
                s.data
                    .sessions
                    .iter()
                    .find(|session| session.id == *id)
                    .map(|session| session.title.clone())
            })
        })
        .unwrap_or_else(|| "Terminal".into())
}

fn node(s: &State, p: Paint, node_value: &Node) -> El {
    match node_value {
        Node::Pane { session_id, .. } => pane(s, p, session_id),
        Node::Split {
            split_id,
            direction,
            ratio,
            first,
            second,
        } => {
            let horizontal = *direction == Direction::Horizontal;
            let ratio = ratio.clamp(0.1, 0.9);
            let id = split_id.clone();
            let drag_id = id.clone();
            let handle = el()
                .key(format!("divider-{id}"))
                .center()
                .hover_fill(p.accent().alpha(0.35))
                .cursor(if horizontal {
                    rune::Cursor::ResizeEw
                } else {
                    rune::Cursor::ResizeNs
                })
                .role("separator")
                .label("Resize terminal split")
                .on_drag(move |s: &mut State, drag, _| {
                    let extent = s
                        .split_extent
                        .get(&drag_id)
                        .copied()
                        .unwrap_or(600.0)
                        .max(1.0);
                    let delta = if horizontal { drag.dx } else { drag.dy };
                    match drag.phase {
                        Phase::Down => s.resize_origin = Some((drag_id.clone(), ratio)),
                        Phase::Move | Phase::Up => {
                            if let Some((which, original)) = &s.resize_origin
                                && which == &drag_id
                                && let Some(root) = &mut s.layout.root
                            {
                                root.resize(
                                    &drag_id,
                                    if drag.cancelled() {
                                        *original
                                    } else {
                                        *original + delta / extent
                                    },
                                );
                            }
                            if drag.phase == Phase::Up {
                                s.resize_origin = None;
                                s.save_layout();
                            }
                        }
                    }
                });
            let handle = if horizontal {
                handle
                    .w(4.0)
                    .h_full()
                    .child(el().w(1.0).h_full().fill(p.k.c.border_muted).a11y_hidden())
            } else {
                handle
                    .h(4.0)
                    .w_full()
                    .child(el().h(1.0).w_full().fill(p.k.c.border_muted).a11y_hidden())
            };
            let split = if horizontal { row() } else { col() };
            let measured = id.clone();
            split
                .key(id)
                .on_layout(move |s: &mut State, rect| {
                    s.split_extent
                        .insert(measured.clone(), if horizontal { rect[2] } else { rect[3] });
                })
                .grow(1.0)
                .w_full()
                .h_full()
                .min_h(0.0)
                .min_w(0.0)
                .child(node(s, p, first).grow(ratio).min_h(0.0).min_w(0.0))
                .child(handle)
                .child(node(s, p, second).grow(1.0 - ratio).min_h(0.0).min_w(0.0))
        }
    }
}

fn pane(s: &State, p: Paint, id: &str) -> El {
    let running = s
        .data
        .sessions
        .iter()
        .any(|session| session.id == id && session.status == "running");
    let info = s.data.sessions.iter().find(|session| session.id == id);
    let title = info.map_or("Terminal", |session| session.title.as_str());
    let failure = info.and_then(|session| session.error.as_deref());
    let selected = s.layout.focus.as_deref() == Some(id);
    let pane_background = if selected {
        p.k.c.bg_base
    } else {
        p.k.c.bg_base.mix(p.k.c.bg_deep, 0.45)
    };
    let focus_id = id.to_owned();
    let close_id = id.to_owned();
    let activate_id = id.to_owned();
    let provider = info
        .map(|session| provider_name(s, session))
        .unwrap_or("shell");
    let activity = info.and_then(|session| session.agent_state(s.agents.get(id)));
    let mut header = row()
        .key(format!("pane-header-{id}"))
        .drag_payload(PaneDrag(id.to_owned()))
        .h(p.m.row_h_compact)
        .w_full()
        .px(12.0)
        .gap(5.0)
        .center_y()
        .fill(pane_background)
        .on_press(move |s: &mut State, tx: &mut Tx| focus(s, &activate_id, tx))
        .child(provider_mark(
            provider,
            if selected {
                p.k.c.text_strong
            } else {
                p.faint()
            },
        ))
        .child(
            label(
                title,
                13.0,
                if selected { 580.0 } else { 460.0 },
                if selected {
                    p.k.c.text_strong
                } else {
                    p.muted()
                },
            )
            .truncate()
            .grow(1.0),
        );
    if let Some(activity) = activity {
        let tone = match activity {
            AgentState::Done => Tone::Success,
            AgentState::Attention | AgentState::Paused => Tone::Warning,
            AgentState::Failed => Tone::Danger,
            _ => Tone::Muted,
        };
        header = header.child(
            StatusPill::new(activity.label())
                .tone(tone)
                .dot(true)
                .compact(true)
                .build(p),
        );
    } else {
        let dot = if running { p.success() } else { p.muted() };
        header = header.child(el().size(6.0, 6.0).radius(3.0).fill(dot).help(if running {
            "Running"
        } else {
            "Exited"
        }));
    }
    let maximized = s.maximized.is_some();
    let actions = row()
        .key(format!("pane-actions-{id}"))
        .center_y()
        .gap(4.0)
        .group_opacity(if selected { 1.0 } else { 0.0 }, 1.0)
        .child(
            small_action(
                p,
                if maximized {
                    &RESTORE_PANE
                } else {
                    &icons::OUTLINE_MAXIMIZE
                },
                if maximized {
                    "Restore panes"
                } else {
                    "Maximize pane"
                },
                move |s, _| {
                    s.maximized = if s.maximized.is_some() {
                        None
                    } else {
                        Some(focus_id.clone())
                    };
                },
            )
            .key(format!("pane-maximize-{id}")),
        )
        .child(small_action(p, &icons::CLOSE, "Close pane", move |s, _| {
            s.close_pane(close_id.clone())
        }));
    header = header.hover_group().child(actions);

    let tab_zoom = s
        .layout
        .tabs
        .as_ref()
        .and_then(|tab| s.tab_zoom.get(&tab.active_id))
        .copied()
        .unwrap_or(0.0);
    let zoom = s.page_zoom + tab_zoom + s.pane_zoom.get(id).copied().unwrap_or(0.0);
    let size = (s.data.preferences.font_size + zoom).clamp(9.0, 32.0);
    let width = size * 0.6;
    let height = (size * s.data.preferences.line_height.clamp(1.0, 2.3)).max(size + 1.0);
    let family = s
        .data
        .preferences
        .font_family
        .split(',')
        .next()
        .unwrap_or("")
        .trim();
    let mut style = TextStyle::new(size, 400.0).mono().lh(height);
    if !family.is_empty() && family != "monospace" {
        style = style.family(rune::Family::intern(family));
    }
    let mut inner = el().size(0.0, 0.0);
    if let Some(frame) = s.frames.get(id) {
        let rows = paint_rows(s, id, frame, p, style, pane_background);
        inner = grid(frame.cols, width, height, rows);
        if selected
            && running
            && let Some((row, col)) = frame.cursor
        {
            inner = inner
                .grid_caret(col, row)
                .grid_caret_color(p.accent())
                .ime_cursor()
                .ime_option_as_alt_mode(rune::OptionAsAlt::Left)
                .ime_purpose(rune::ImePurpose::Terminal);
        }
    }
    let input_id = id.to_owned();
    let wheel_id = id.to_owned();
    let paste_id = id.to_owned();
    let size_id = id.to_owned();
    let drag_id = id.to_owned();
    let context_id = id.to_owned();
    let mut terminal = col()
        .key(format!("terminal-{id}"))
        .grow(1.0)
        .min_h(0.0)
        .min_w(0.0)
        .w_full()
        .padding(TERMINAL_PADDING)
        .focusable(true)
        .role("terminal")
        .label(format!("{title} terminal"))
        .fill(pane_background)
        .cursor(rune::Cursor::Text)
        .on_key(move |s: &mut State, event, tx| key(s, &input_id, event, tx))
        .on_paste(move |s: &mut State, text, _| paste(s, &paste_id, text))
        .on_layout(move |s: &mut State, rect| {
            if running {
                let rows = ((rect[3] - 2.0 * TERMINAL_PADDING) / height)
                    .floor()
                    .clamp(2.0, 200.0) as u16;
                let cols = ((rect[2] - 2.0 * TERMINAL_PADDING) / width)
                    .floor()
                    .clamp(4.0, 400.0) as u16;
                s.resize(size_id.clone(), rows, cols);
            }
        })
        .on_wheel(move |s: &mut State, event, _| {
            if event.dy == 0.0 {
                return false;
            }
            let delta = (event.dy / height).abs().ceil().clamp(1.0, 20.0) as isize
                * if event.dy > 0.0 { 1 } else { -1 };
            let id = wheel_id.clone();
            let (row, col) = cell_at(event.x, event.y, width, height);
            if !event.mods.shift
                && send_mouse(s, &id, if delta > 0 { 64 } else { 65 }, row, col, false)
            {
                return true;
            }
            s.request(move |core| core.scroll(&id, delta));
            true
        })
        .on_drag(move |s: &mut State, drag, tx| {
            let (row, col) = cell_at(drag.x, drag.y, width, height);
            if drag.phase == Phase::Down {
                focus(s, &drag_id, tx);
            }
            if !tx.mods().shift && mouse_drag(s, &drag_id, row, col, drag.phase) {
                return;
            }
            match drag.phase {
                Phase::Down => {
                    s.selection = Some(Selection {
                        id: drag_id.clone(),
                        start: (row, col),
                        end: (row, col),
                    })
                }
                Phase::Move | Phase::Up => {
                    if let Some(selection) = &mut s.selection
                        && selection.id == drag_id
                    {
                        selection.end = (row, col);
                    }
                    if drag.phase == Phase::Up && tx.mods().cmd {
                        open_link(s, &drag_id, row, col, tx);
                    }
                }
            }
        })
        .on_secondary_press(move |s: &mut State, point, tx| {
            pane_session_menu(s, &context_id, point, tx)
        });
    if let Some(error) = failure {
        terminal = terminal.child(label(error, 11.0, 500.0, p.danger()).wrap());
    }
    terminal = terminal.child(inner);
    let drop_id = id.to_owned();
    clip(
        col()
            .key(format!("pane-{id}"))
            .on_payload_drop_as(move |s: &mut State, source: &PaneDrag, point, tx| {
                let x = point.x / point.w.max(1.0);
                let y = point.y / point.h.max(1.0);
                let placement = if x < 0.22 {
                    Some((Direction::Horizontal, true))
                } else if x > 0.78 {
                    Some((Direction::Horizontal, false))
                } else if y < 0.24 {
                    Some((Direction::Vertical, true))
                } else if y > 0.76 {
                    Some((Direction::Vertical, false))
                } else {
                    None
                };
                s.layout.move_pane(&source.0, &drop_id, placement);
                s.save_layout();
                tx.focus(format!("terminal-{}", source.0), false);
            })
            .grow(1.0)
            .min_w(0.0)
            .min_h(0.0)
            .child(header)
            .child(clip(terminal)),
    )
}

fn cell_at(x: f32, y: f32, width: f32, height: f32) -> (u16, u16) {
    (
        ((y - TERMINAL_PADDING) / height).floor().max(0.0) as u16,
        ((x - TERMINAL_PADDING) / width).floor().max(0.0) as u16,
    )
}

fn focus(s: &mut State, id: &str, tx: &mut Tx) {
    if s.layout.focus.as_deref() != Some(id) {
        s.layout.focus = Some(id.into());
        s.save_layout();
    }
    tx.focus(format!("terminal-{id}"), false);
}

fn paint_rows(
    s: &State,
    id: &str,
    frame: &Frame,
    p: Paint,
    style: TextStyle,
    background: Color,
) -> Vec<Rc<GridRow>> {
    let mut all = s.painted.borrow_mut();
    let cache = all.entry(id.into()).or_insert_with(|| Painted {
        style,
        dark: p.dark(),
        background,
        rows: Vec::new(),
    });
    if cache.style != style || cache.dark != p.dark() || cache.background != background {
        cache.style = style;
        cache.dark = p.dark();
        cache.background = background;
        cache.rows.clear();
    }
    let selection = s.selection.as_ref().filter(|selection| selection.id == id);
    let mut new = Vec::with_capacity(frame.rows.len());
    let mut painted = Vec::with_capacity(frame.rows.len());
    for (index, cells) in frame.rows.iter().enumerate() {
        let range =
            selection.and_then(|selection| selection_columns(selection, index as u16, frame.cols));
        let cached = cache
            .rows
            .get(index)
            .filter(|(old, _)| Arc::ptr_eq(old, cells))
            .map(|(_, row)| row.clone());
        let base = cached.unwrap_or_else(|| Rc::new(paint_row(cells, p, style, None, background)));
        painted.push(if range.is_some() {
            Rc::new(paint_row(cells, p, style, range, background))
        } else {
            base.clone()
        });
        new.push((cells.clone(), base));
    }
    cache.rows = new;
    painted
}

fn selection_columns(selection: &Selection, row: u16, cols: u16) -> Option<(u16, u16)> {
    let start = selection.start.min(selection.end);
    let end = selection.start.max(selection.end);
    if start == end || !(start.0..=end.0).contains(&row) {
        return None;
    }
    let first = if start.0 == row { start.1 } else { 0 };
    let last = if end.0 == row {
        end.1.saturating_add(1).min(cols)
    } else {
        cols
    };
    (first < last).then_some((first, last))
}

fn paint_row(
    cells: &[vt100::Cell],
    p: Paint,
    style: TextStyle,
    selection: Option<(u16, u16)>,
    base_background: Color,
) -> GridRow {
    let narrow: String = cells
        .iter()
        .map(|cell| {
            if plain_narrow(cell) {
                char::from(cell.contents().as_bytes()[0])
            } else {
                ' '
            }
        })
        .collect();
    let mut line = GridRow::new(narrow, Vec::new(), style).color(p.text());
    let mut shapes = None;
    let mut reading = String::new();
    let mut background: Option<(u16, u16, Color)> = None;
    for (index, cell) in cells.iter().enumerate() {
        let col = index as u16;
        if !cell.is_wide_continuation() {
            if cell.has_contents() {
                reading.push_str(cell.contents());
            } else {
                reading.push(' ');
            }
        }
        let mut fg = ansi(cell.fgcolor(), p.text(), p.dark());
        let mut bg = ansi(cell.bgcolor(), base_background, p.dark());
        if cell.inverse() {
            std::mem::swap(&mut fg, &mut bg);
        }
        if selection.is_some_and(|(start, end)| (start..end).contains(&col)) {
            bg = if p.dark() {
                Color::srgb(0x264f78)
            } else {
                Color::srgb(0xdce6fd)
            };
        }
        match background {
            Some((start, _, color)) if color == bg => background = Some((start, col + 1, color)),
            Some((start, end, color)) => {
                if color != base_background {
                    line = line.fill(start, end, color);
                }
                background = Some((col, col + 1, bg));
            }
            None => background = Some((col, col + 1, bg)),
        }
        if cell.has_contents() && !cell.is_wide_continuation() && !plain_narrow(cell) {
            let mut face = style;
            face.weight = if cell.bold() { 650.0 } else { 400.0 };
            face.italic = cell.italic();
            if cell.dim() {
                fg = fg.alpha(0.64);
            }
            let wide = if cell.is_wide() { 2 } else { 1 };
            let value = cell.contents();
            if let Some([left, top, right, bottom]) = block_geometry(value) {
                let width = style.size * 0.6;
                let height = style.line_height;
                let x = f32::from(col) * width;
                let block = [
                    x + left * width,
                    top * height,
                    (right - left) * width,
                    (bottom - top) * height,
                ];
                let shape = shapes.take().unwrap_or_else(rune::Shape::new);
                shapes = Some(shape.rect(block, fg));
            } else {
                line = line.cell(col, wide, value.to_owned(), face, fg);
            }
            if cell.underline() {
                line = line.cell_decoration(col, rune::TextDecoration::underline(0..value.len()));
            }
        }
    }
    if let Some((start, end, color)) = background
        && color != base_background
    {
        line = line.fill(start, end, color);
    }
    if let Some(shapes) = shapes {
        line = line.shape(shapes);
    }
    line.reading_line(reading.trim_end().to_owned())
}

fn plain_narrow(cell: &vt100::Cell) -> bool {
    matches!(cell.contents().as_bytes(), [b' '..=b'~'])
        && cell.fgcolor() == vt100::Color::Default
        && !cell.inverse()
        && !cell.bold()
        && !cell.italic()
        && !cell.underline()
        && !cell.dim()
}

fn block_geometry(value: &str) -> Option<[f32; 4]> {
    let mut chars = value.chars();
    let glyph = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    Some(match glyph {
        '▀' => [0.0, 0.0, 1.0, 0.5],
        '▁'..='█' => [0.0, 1.0 - ((glyph as u32 - 0x2580) as f32 / 8.0), 1.0, 1.0],
        '▉'..='▏' => [0.0, 0.0, (0x2590 - glyph as u32) as f32 / 8.0, 1.0],
        '▐' => [0.5, 0.0, 1.0, 1.0],
        '▔' => [0.0, 0.0, 1.0, 0.125],
        '▕' => [0.875, 0.0, 1.0, 1.0],
        _ => return None,
    })
}

#[cfg(all(test, feature = "diagnostics"))]
mod pane_action_tests {
    use super::*;
    use crate::{
        domain::Session,
        layout::{Layout, Node},
        workspace::Data,
    };
    use rune::{Env, Runtime};
    use std::path::PathBuf;

    fn state(selected: bool) -> State {
        let id = "shell";
        State {
            data: Data {
                sessions: vec![Session {
                    id: id.into(),
                    project_id: "project".into(),
                    title: "Shell".into(),
                    preset: "shell".into(),
                    command: None,
                    cwd: PathBuf::from("/repo"),
                    worktree: None,
                    status: "running".into(),
                    exit_code: None,
                    task_id: None,
                    native_id: None,
                    native_provider: None,
                    is_agent_session: false,
                    archived: false,
                    pinned: false,
                    unread: false,
                    notes: String::new(),
                    next_action: String::new(),
                    error: None,
                    last_used: String::new(),
                    last_cwd: None,
                    resume_pending: false,
                    transport: "terminal".into(),
                }],
                ..Data::default()
            },
            layout: Layout {
                root: Some(Node::Pane {
                    pane_id: "pane".into(),
                    session_id: id.into(),
                }),
                focus: selected.then(|| id.into()),
                ..Layout::default()
            },
            sidebar_pane: rune_kit::shell::PaneState::new(288.0)
                .range(220.0, 410.0)
                .collapsed(),
            git_pane: rune_kit::shell::PaneState::new(crate::ui::INSPECTOR_DEFAULT_WIDTH)
                .range(
                    crate::ui::INSPECTOR_MIN_WIDTH,
                    crate::ui::INSPECTOR_MAX_WIDTH,
                )
                .collapsed(),
            panes_initialized: true,
            ..State::default()
        }
    }

    fn view(s: &State, cx: &mut rune::Cx<State>) -> El {
        let p = Paint::from_cx(cx, Some(true), DensityProfile::Workspace);
        pane(s, p, "shell")
    }

    fn appearance(rt: &Runtime<State>, key: &str) -> (Option<Color>, Option<Color>) {
        let elements = rt.elements();
        let item = elements
            .iter()
            .find(|item| item.key.as_deref() == Some(key))
            .unwrap_or_else(|| panic!("Missing pane element {key}"));
        (item.effective_fill, item.border_color)
    }

    fn opacity(rt: &Runtime<State>, key: &str) -> f32 {
        let elements = rt.elements();
        elements
            .iter()
            .find(|item| item.key.as_deref() == Some(key))
            .unwrap_or_else(|| {
                panic!(
                    "Missing pane action group {key}; elements: {:?}",
                    elements
                        .iter()
                        .filter_map(|item| item.key.as_deref())
                        .collect::<Vec<_>>()
                )
            })
            .opacity
    }

    #[test]
    fn pane_actions_show_for_active_or_hovered_header_only() {
        let mut rt = Runtime::new(state(false), view, (1000.0, 700.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(opacity(&rt, "pane-actions-shell") < 0.1);
        assert!(!rt.elements().iter().any(|item| {
            item.label.as_deref() == Some("Session actions")
                || item.accessible_name.as_deref() == Some("Session actions")
        }));
        let inactive_header = appearance(&rt, "pane-header-shell");
        let inactive_terminal = appearance(&rt, "terminal-shell");
        assert_eq!(inactive_header.0, inactive_terminal.0);
        assert_eq!(inactive_header.1, None);

        let header = rt
            .elements()
            .into_iter()
            .find(|item| item.key.as_deref() == Some("pane-header-shell"))
            .expect("pane header");
        rt.pointer_move(header.rect[0] + 80.0, header.rect[1] + header.rect[3] / 2.0);
        rt.frame(0.2);
        assert!(opacity(&rt, "pane-actions-shell") > 0.9);

        let terminal = rt
            .elements()
            .into_iter()
            .find(|item| item.key.as_deref() == Some("terminal-shell"))
            .expect("terminal body");
        rt.pointer_move(terminal.rect[0] + 80.0, terminal.rect[1] + 100.0);
        rt.frame(0.2);
        assert!(opacity(&rt, "pane-actions-shell") < 0.1);

        let mut active = Runtime::new(state(true), view, (1000.0, 700.0), Env::new(true, 1.0));
        active.frame(0.0);
        assert!(opacity(&active, "pane-actions-shell") > 0.9);
        let active_header = appearance(&active, "pane-header-shell");
        let active_terminal = appearance(&active, "terminal-shell");
        assert_eq!(active_header.0, active_terminal.0);
        assert_ne!(active_header.0, inactive_header.0);
        assert_eq!(active_header.1, None);
    }
}

fn ansi(color: vt100::Color, default: Color, dark: bool) -> Color {
    // VS Code Dark Modern and Orbit Light terminal palettes.
    const DARK: [u32; 16] = [
        0x2f3337, 0xcd3131, 0x0dbc79, 0xe5e510, 0x2472c8, 0xbc3fbc, 0x11a8cd, 0xe5e5e5, 0x85878e,
        0xf14c4c, 0x23d18b, 0xf5f543, 0x3b8eea, 0xd670d6, 0x29b8db, 0xe5e5e5,
    ];
    const LIGHT: [u32; 16] = [
        0x27292e, 0xae3434, 0x047454, 0xa35c13, 0x265ad9, 0x8f3597, 0x066a80, 0x535963, 0x676b74,
        0xad2636, 0x19896c, 0x9b5817, 0x2457b9, 0x963493, 0x0b6b81, 0x212328,
    ];
    match color {
        vt100::Color::Default => default,
        vt100::Color::Rgb(r, g, b) => {
            Color::srgb(u32::from(r) << 16 | u32::from(g) << 8 | u32::from(b))
        }
        vt100::Color::Idx(i @ 0..=15) => Color::srgb(if dark {
            DARK[i as usize]
        } else {
            LIGHT[i as usize]
        }),
        vt100::Color::Idx(i @ 16..=231) => {
            let index = u32::from(i) - 16;
            let level = |c| if c == 0 { 0 } else { 55 + 40 * c };
            Color::srgb((level(index / 36) << 16) | (level(index / 6 % 6) << 8) | level(index % 6))
        }
        vt100::Color::Idx(i) => Color::srgb((8 + u32::from(i - 232) * 10) * 0x010101),
    }
}

fn copy_selection(s: &mut State, id: &str, tx: &mut Tx) {
    let Some(frame) = s.frames.get(id) else {
        return;
    };
    let selection = s
        .selection
        .as_ref()
        .filter(|selection| selection.id == id && selection.start != selection.end);
    let mut lines = Vec::new();
    for (index, cells) in frame.rows.iter().enumerate() {
        let range = match selection {
            Some(selection) => selection_columns(selection, index as u16, frame.cols),
            None => Some((0, frame.cols)),
        };
        if let Some((first, last)) = range {
            let line = cells
                .iter()
                .skip(first as usize)
                .take((last - first) as usize)
                .filter(|cell| !cell.is_wide_continuation())
                .map(|cell| {
                    if cell.has_contents() {
                        cell.contents()
                    } else {
                        " "
                    }
                })
                .collect::<String>();
            lines.push(line.trim_end().to_owned());
        }
    }
    tx.copy(lines.join("\n").trim_end_matches('\n').to_owned());
}

fn open_link(s: &mut State, id: &str, row: u16, col: u16, tx: &mut Tx) {
    let Some(cells) = s
        .frames
        .get(id)
        .and_then(|frame| frame.rows.get(row as usize))
    else {
        return;
    };
    let word = cells[..(col as usize).min(cells.len())]
        .iter()
        .rev()
        .take_while(|c| c.has_contents() && !c.contents().contains(char::is_whitespace))
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .chain(
            cells
                .iter()
                .skip(col as usize)
                .take_while(|c| c.has_contents() && !c.contents().contains(char::is_whitespace)),
        )
        .map(vt100::Cell::contents)
        .collect::<String>();
    let url = word.trim_matches(['"', '\'', '<', '>', '(', ')', '[', ']', ',', '.']);
    if (url.starts_with("https://") || url.starts_with("http://"))
        && let Err(error) = tx.open_url(url)
    {
        s.notice = Some(error.to_string());
    }
}

fn paste(s: &mut State, id: &str, text: &str) {
    let bracketed = s.frames.get(id).is_some_and(|frame| frame.bracketed_paste);
    let mut value = text.replace('\u{1b}', "");
    if bracketed {
        value = format!("\x1b[200~{value}\x1b[201~");
    } else {
        value = value.replace("\r\n", "\r").replace('\n', "\r");
    }
    send(s, id, value.into_bytes());
}

fn send(s: &mut State, id: &str, bytes: Vec<u8>) {
    if !s
        .data
        .sessions
        .iter()
        .any(|session| session.id == id && session.status == "running")
    {
        return;
    }
    let id = id.to_owned();
    s.request(move |core| core.input(&id, bytes));
}

fn key(s: &mut State, id: &str, event: &KeyEvent, tx: &mut Tx) -> bool {
    if event.mods.cmd {
        match event.edit_command() {
            Some('c') => {
                copy_selection(s, id, tx);
                return true;
            }
            Some('v') => {
                let id = id.to_owned();
                tx.read_clipboard(move |s: &mut State, content, _| {
                    paste(s, &id, content.text());
                });
                return true;
            }
            _ => return false,
        }
    }
    if event.mods.shift && matches!(event.key, Key::PageUp | Key::PageDown) {
        let id = id.to_owned();
        let delta = if event.key == Key::PageUp { 20 } else { -20 };
        s.request(move |core| core.scroll(&id, delta));
        return true;
    }
    let application = s
        .frames
        .get(id)
        .is_some_and(|frame| frame.application_cursor);
    if let Some(bytes) = encode_key(event, application, tx.key_base()) {
        send(s, id, bytes);
        true
    } else {
        false
    }
}

fn encode_key(event: &KeyEvent, application: bool, base: Option<char>) -> Option<Vec<u8>> {
    let mods = event.mods;
    let modifier = 1 + u8::from(mods.shift) + 2 * u8::from(mods.alt) + 4 * u8::from(mods.ctrl);
    let arrow = match event.key {
        Key::Up => Some('A'),
        Key::Down => Some('B'),
        Key::Right => Some('C'),
        Key::Left => Some('D'),
        Key::Home => Some('H'),
        Key::End => Some('F'),
        _ => None,
    };
    if let Some(arrow) = arrow {
        let code = if modifier != 1 {
            format!("\x1b[1;{modifier}{arrow}")
        } else if application {
            format!("\x1bO{arrow}")
        } else {
            format!("\x1b[{arrow}")
        };
        return Some(code.into_bytes());
    }
    let code = match &event.key {
        Key::Text(text) => {
            if mods.ctrl {
                let char = base.or_else(|| text.chars().next())?;
                let value = match char {
                    'a'..='z' | 'A'..='Z' => char.to_ascii_uppercase() as u8 & 31,
                    ' ' | '@' | '2' => 0,
                    '[' | '3' => 27,
                    '\\' | '4' => 28,
                    ']' | '5' => 29,
                    '^' | '6' => 30,
                    '_' | '7' => 31,
                    '?' | '8' => 127,
                    c if c.is_ascii_control() => c as u8,
                    _ => return None,
                };
                return Some(if mods.alt {
                    vec![27, value]
                } else {
                    vec![value]
                });
            }
            return Some(text.as_bytes().to_vec());
        }
        Key::Enter => "\r",
        Key::Tab if mods.shift => "\x1b[Z",
        Key::Tab => "\t",
        Key::Escape => "\x1b",
        Key::Backspace if mods.ctrl => "\x08",
        Key::Backspace => "\x7f",
        Key::Function(1..=4) => {
            let Key::Function(f) = event.key else {
                unreachable!()
            };
            let letter = char::from(b'P' + f - 1);
            return Some(
                if modifier == 1 {
                    format!("\x1bO{letter}")
                } else {
                    format!("\x1b[1;{modifier}{letter}")
                }
                .into_bytes(),
            );
        }
        Key::Delete | Key::Insert | Key::PageUp | Key::PageDown | Key::Function(5..=12) => {
            let number = match event.key {
                Key::Delete => 3,
                Key::Insert => 2,
                Key::PageUp => 5,
                Key::PageDown => 6,
                Key::Function(f) => [15, 17, 18, 19, 20, 21, 23, 24][(f - 5) as usize],
                _ => unreachable!(),
            };
            return Some(
                if modifier == 1 {
                    format!("\x1b[{number}~")
                } else {
                    format!("\x1b[{number};{modifier}~")
                }
                .into_bytes(),
            );
        }
        _ => return None,
    };
    let mut bytes = Vec::new();
    if mods.alt {
        bytes.push(27);
    }
    bytes.extend(code.bytes());
    Some(bytes)
}

fn mouse_drag(s: &mut State, id: &str, row: u16, col: u16, phase: Phase) -> bool {
    let behavior = s.frames.get(id).map(|frame| frame.mouse);
    match (phase, behavior) {
        (_, None | Some(vt100::MouseProtocolMode::None)) => false,
        (Phase::Down, _) => send_mouse(s, id, 0, row, col, false),
        (
            Phase::Move,
            Some(vt100::MouseProtocolMode::ButtonMotion | vt100::MouseProtocolMode::AnyMotion),
        ) => send_mouse(s, id, 32, row, col, false),
        (Phase::Up, Some(vt100::MouseProtocolMode::Press)) => true,
        (Phase::Up, _) => send_mouse(s, id, 0, row, col, true),
        _ => true,
    }
}

fn send_mouse(s: &mut State, id: &str, button: u8, row: u16, col: u16, release: bool) -> bool {
    let Some(frame) = s.frames.get(id) else {
        return false;
    };
    if frame.mouse == vt100::MouseProtocolMode::None || frame.scroll != 0 {
        return false;
    }
    let row = row
        .min(frame.rows.len().saturating_sub(1) as u16)
        .saturating_add(1);
    let col = col.min(frame.cols.saturating_sub(1)).saturating_add(1);
    let bytes = match frame.mouse_encoding {
        vt100::MouseProtocolEncoding::Sgr => format!(
            "\x1b[<{button};{col};{row}{}",
            if release { 'm' } else { 'M' }
        )
        .into_bytes(),
        _ if row <= 223 && col <= 223 => vec![
            27,
            b'[',
            b'M',
            32 + if release { 3 } else { button },
            32 + col as u8,
            32 + row as u8,
        ],
        _ => return true,
    };
    send(s, id, bytes);
    true
}

pub(super) fn ime(s: &mut State, event: &Ime, tx: &mut Tx) -> bool {
    if s.view != View::Terminal || s.dialog.is_some() || tx.text_focused() {
        return false;
    }
    if let Ime::Commit(text) = event
        && let Some(id) = s.focused()
    {
        send(s, &id, text.as_bytes().to_vec());
        return true;
    }
    false
}
