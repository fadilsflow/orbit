use super::*;
use design::{icons, mark};
use rune_kit::shell::Toolbar;

const TOP_CONTROL_SIZE: f32 = 24.0;
const TOP_CONTROL_GAP: f32 = 6.0;
const TOP_CLUSTER_GAP: f32 = 8.0;
const HEADER_TABS_GAP: f32 = 8.0;
const SIDEBAR_NAV_TRAILING: f32 = 8.0;
const TOGGLE_GAP: f32 = 8.0;
const PAST_LIGHTS: f32 = 8.0;
const SIDEBAR_EDGE: f32 = 12.0;
const NAV_PAIR_WIDTH: f32 = TOP_CONTROL_SIZE * 2.0 + TOP_CONTROL_GAP;
const COLLAPSED_CONTENT_LEADING: f32 =
    TOP_CONTROL_SIZE + TOP_CLUSTER_GAP + NAV_PAIR_WIDTH + HEADER_TABS_GAP;

fn toggle_x(cx: &Cx<State>) -> f32 {
    let inset = cx.titlebar_inset();
    if inset > 0.0 {
        inset + PAST_LIGHTS
    } else {
        SIDEBAR_EDGE
    }
}

/// Fixed window controls that ride over the native sidebar titlebar band: an icon-only command
/// palette button directly right of the native sidebar toggle, and workspace back/forward
/// buttons aligned to the sidebar edge (gliding beside the palette button when collapsed).
pub(super) fn fixed_controls(
    s: &State,
    p: Paint,
    cx: &Cx<State>,
    sidebar_visible: bool,
    sidebar_width: f32,
    sidebar_resizing: bool,
) -> Vec<El> {
    let toggle_x = toggle_x(cx);
    let search_x = toggle_x + TOP_CONTROL_SIZE + TOGGLE_GAP;
    let collapsed_nav_x = search_x + TOP_CONTROL_SIZE + TOP_CLUSTER_GAP;
    let nav_x = if sidebar_visible {
        (sidebar_width - SIDEBAR_NAV_TRAILING - NAV_PAIR_WIDTH).max(collapsed_nav_x)
    } else {
        collapsed_nav_x
    };
    let top = anomaly_rune_ui::PANEL_INSET;
    let band_height = rune_kit::shell::toolbar_height(p.k);

    let search = row()
        .key("window-command-palette")
        .absolute(search_x, top)
        .h(band_height)
        .center_y()
        .child(
            design::icon_control(&icons::MAGNIFYING_GLASS, "Command palette (⌘K)")
                .side(TOP_CONTROL_SIZE)
                .shortcut("cmd+k")
                .on_press(|s: &mut State, tx: &mut Tx| {
                    s.open_palette_from(tx, Some("sidebar-command-palette"))
                })
                .build(p.k)
                .key("sidebar-command-palette"),
        );

    let nav = row()
        .key("window-nav-controls")
        .absolute(nav_x, top)
        .h(band_height)
        .center_y()
        .gap(TOP_CONTROL_GAP)
        .child(
            design::icon_control(&icons::CHEVRON_LEFT, "Workspace back")
                .side(TOP_CONTROL_SIZE)
                .disabled(s.workspace_index == 0)
                .on_press(|s: &mut State| s.navigate(-1))
                .build(p.k)
                .key("sidebar-workspace-back"),
        )
        .child(
            design::icon_control(&icons::CHEVRON_RIGHT, "Workspace forward")
                .side(TOP_CONTROL_SIZE)
                .disabled(s.workspace_index.saturating_add(1) >= s.workspace_history.len())
                .on_press(|s: &mut State| s.navigate(1))
                .build(p.k)
                .key("sidebar-workspace-forward"),
        );
    let nav = if !cx.is_reduced_motion() && !sidebar_resizing {
        nav.motion(PaneMotion::default().spring_for(p.k, sidebar_width))
    } else {
        nav
    };
    vec![search, nav]
}

/// The workspace toolbar: left-aligned terminal tabs or the active view title, leaving room for
/// the fixed window controls while the sidebar is collapsed.
pub(super) fn toolbar(s: &State, p: Paint, layer: &mut Vec<El>) -> Toolbar {
    let content = if s.view == View::Terminal
        && (!s.layout.all_tabs().is_empty() || !s.file_tabs.is_empty())
    {
        terminal::header_tabs(s, p, layer)
            .key("header-tabs")
            .min_w(0.0)
            .h_full()
    } else {
        let (title_icon, title_text) = match s.view {
            View::Terminal => (&icons::TERMINAL, "Terminal"),
            View::Chat => (&icons::SPEECH_BUBBLE, "Chat"),
            View::Tasks => (&icons::CHECKLIST, "Tasks"),
            View::Control => (&icons::STATUS, "Control Center"),
            View::Settings => (&icons::SETTINGS_GEAR, "Settings"),
        };
        row()
            .key("header-title")
            .center_y()
            .gap(6.0)
            .min_w(0.0)
            .child(mark(title_icon, p.k.c.icon_muted))
            .child(
                text(title_text)
                    .font(p.title())
                    .color(p.text())
                    .truncate()
                    .min_w(0.0),
            )
    };

    let mut leading = row().key("toolbar-leading").center_y().h_full().min_w(0.0);
    if !s.sidebar_is_open() {
        leading = leading.child(
            el().key("toolbar-collapsed-clear")
                .w(COLLAPSED_CONTENT_LEADING)
                .h_full()
                .a11y_hidden(),
        );
    }
    leading = leading.child(content.shrink().min_w(0.0));

    Toolbar::new()
        .label(match s.view {
            View::Terminal => "Workspace toolbar",
            View::Chat => "Agent Chat toolbar",
            View::Tasks => "Tasks toolbar",
            View::Control => "Control Center toolbar",
            View::Settings => "Settings toolbar",
        })
        .leading(leading)
}
