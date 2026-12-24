use super::*;
use design::{icon_control, icons, mark};
use rune::Spring;
use rune_kit::shell::PaneMotion;

const TOP_CONTROL_SIZE: f32 = 24.0;
const TOP_CONTROL_GAP: f32 = 6.0;
const TOP_PAIR_WIDTH: f32 = TOP_CONTROL_SIZE * 2.0 + TOP_CONTROL_GAP;
const TOP_CLUSTER_GAP: f32 = 10.0;
const SIDEBAR_NAV_TRAILING: f32 = 8.0;
const HEADER_TABS_GAP: f32 = 8.0;

pub(super) fn control_leading(inset: rune::ChromeInsets, full_screen: bool) -> f32 {
    if full_screen {
        8.0
    } else {
        inset.leading.max(78.0) + 14.0
    }
}

pub(super) fn header_spring(k: &Kit, sidebar_width: f32) -> Spring {
    PaneMotion::default().spring_for(k, sidebar_width)
}

fn collapsed_nav_x(inset: rune::ChromeInsets, full_screen: bool) -> f32 {
    control_leading(inset, full_screen) + TOP_PAIR_WIDTH + TOP_CLUSTER_GAP
}

fn collapsed_content_leading(inset: rune::ChromeInsets, full_screen: bool) -> f32 {
    collapsed_nav_x(inset, full_screen) + TOP_PAIR_WIDTH + HEADER_TABS_GAP
}

/// Fixed sidebar toggle and search controls pinned over the left chrome band.
/// They live outside `SplitView` so their position never shifts during collapse.
pub(super) fn fixed_top_controls(
    s: &State,
    k: &Kit,
    inset: rune::ChromeInsets,
    sidebar_visible: bool,
    full_screen: bool,
) -> El {
    let (toggle_icon, toggle_label) = if sidebar_visible {
        (&icons::SIDEBAR_ACTIVE, "Hide sidebar (⌘B)")
    } else {
        (&icons::SIDEBAR, "Show sidebar (⌘B)")
    };

    row()
        .key("window-top-controls")
        .absolute(control_leading(inset, full_screen), inset.top)
        .h(design::CHROME_HEIGHT)
        .center_y()
        .gap(TOP_CONTROL_GAP)
        .child(
            icon_control(toggle_icon, toggle_label)
                .side(TOP_CONTROL_SIZE)
                .variant(rune_kit::IconButtonVariant::Outline)
                .disabled(s.view == View::Settings)
                .on_press(|s: &mut State| s.set_sidebar_open(!s.sidebar_is_open()))
                .build(k)
                .key("sidebar-toggle"),
        )
        .child(
            icon_control(&icons::MAGNIFYING_GLASS, "Command palette (⌘K)")
                .side(TOP_CONTROL_SIZE)
                .shortcut("cmd+k")
                .on_press(|s: &mut State| s.open_palette())
                .build(k)
                .key("sidebar-command-palette"),
        )
}

/// Workspace back/forward controls pinned over the top chrome band.
/// Aligned flush to the sidebar's right border when open, and glides smoothly
/// beside the search button when the sidebar collapses.
pub(super) fn fixed_nav_controls(
    s: &State,
    k: &Kit,
    inset: rune::ChromeInsets,
    sidebar_visible: bool,
    sidebar_width: f32,
    full_screen: bool,
    animate: Option<Spring>,
) -> El {
    let collapsed_x = collapsed_nav_x(inset, full_screen);
    let x = if sidebar_visible {
        (sidebar_width - SIDEBAR_NAV_TRAILING - TOP_PAIR_WIDTH).max(collapsed_x)
    } else {
        collapsed_x
    };

    let nav = row()
        .key("window-nav-controls")
        .absolute(x, inset.top)
        .h(design::CHROME_HEIGHT)
        .center_y()
        .gap(TOP_CONTROL_GAP)
        .child(
            icon_control(&icons::CHEVRON_LEFT, "Workspace back")
                .side(TOP_CONTROL_SIZE)
                .disabled(s.workspace_index == 0)
                .on_press(|s: &mut State| s.navigate(-1))
                .build(k)
                .key("sidebar-workspace-back"),
        )
        .child(
            icon_control(&icons::CHEVRON_RIGHT, "Workspace forward")
                .side(TOP_CONTROL_SIZE)
                .disabled(s.workspace_index.saturating_add(1) >= s.workspace_history.len())
                .on_press(|s: &mut State| s.navigate(1))
                .build(k)
                .key("sidebar-workspace-forward"),
        );

    if let Some(spring) = animate {
        nav.motion(spring)
    } else {
        nav
    }
}

/// Compact unified header inside the main workspace (right side of the split shell).
/// Starts flush against the sidebar's right border when open, with a bottom rule
/// that runs only across the main area while the sidebar chrome stays seamless.
pub(super) fn main_header(
    s: &State,
    p: &Palette,
    k: &Kit,
    inset: rune::ChromeInsets,
    sidebar_visible: bool,
    full_screen: bool,
    animate: Option<Spring>,
) -> El {
    let clear_width = if sidebar_visible {
        0.0
    } else {
        collapsed_content_leading(inset, full_screen)
    };
    let mut clear = el()
        .key("header-controls-clear")
        .w(clear_width)
        .h_full()
        .a11y_hidden();
    if let Some(spring) = animate {
        clear = clear.motion(spring);
    }

    let mut header = row()
        .key("main-header")
        .w_full()
        .h(design::CHROME_HEIGHT)
        .center_y()
        .pr(inset.trailing.max(8.0))
        .fill(p.surface)
        .border_sides([0.0, 0.0, 1.0, 0.0], p.rule)
        .window_drag()
        .child(clear);

    if s.view == View::Terminal {
        header = header.child(
            terminal::header_tabs(s, p, k)
                .key("header-tabs")
                .pl(if sidebar_visible { 8.0 } else { 0.0 })
                .grow(1.0)
                .min_w(0.0)
                .h_full(),
        );
    } else {
        let (title_icon, title_text) = match s.view {
            View::Tasks => (&icons::CHECKLIST, "Tasks"),
            View::Settings => (&icons::SETTINGS_GEAR, "Settings"),
            View::Control => (&icons::STATUS, "Control Center"),
            View::Terminal => (&icons::TERMINAL, "Terminal"),
        };
        header = header.child(
            row()
                .key("header-title")
                .center_y()
                .gap(6.0)
                .pl(if sidebar_visible { 14.0 } else { 6.0 })
                .grow(1.0)
                .min_w(0.0)
                .child(mark(title_icon, p.quiet))
                .child(label(title_text, 12.5, 600.0, p.ink_bright).truncate()),
        );
    }

    header
}
