use super::*;
use design::{icon_button, icon_control, icons, mark};
use rune_kit::{Badge, BadgeVariant};

/// Compact unified header inside the main workspace (right side of the Orca shell).
/// Terminal view embeds the tab strip directly here so there is no stacked double header.
pub(super) fn main_header(
    s: &State,
    p: &Palette,
    k: &Kit,
    inset: rune::ChromeInsets,
    sidebar_visible: bool,
    compact: bool,
    full_screen: bool,
) -> El {
    let mut header = row()
        .key("main-header")
        .w_full()
        .h(design::CHROME_HEIGHT)
        .center_y()
        .gap(6.0)
        .pr(inset.trailing.max(8.0))
        .pl(if sidebar_visible || full_screen {
            8.0
        } else {
            // The native traffic-light inset is already reserved by the titlebar.
            // Use a separate clearance block so the first app control never sits
            // flush against the left-side window controls.
            6.0
        })
        .fill(p.surface)
        .border_sides([0.0, 0.0, 1.0, 0.0], p.rule)
        .window_drag();

    // When the sidebar is collapsed, keep restore and navigation controls separated
    // from the native macOS window controls and from the tab strip.
    if !sidebar_visible {
        if !full_screen {
            let traffic_light_clearance = inset.leading.max(78.0) + 14.0;
            header = header.child(el().w(traffic_light_clearance).h_full().a11y_hidden());
        }
        header = header.child(
            icon_control(&icons::SIDEBAR, "Show sidebar (⌘B)")
                .disabled(s.view == View::Settings)
                .on_press(|s: &mut State| s.preferences(|prefs| prefs.sidebar_collapsed = false))
                .build(k)
                .key("sidebar-toggle-collapsed"),
        );

        if !compact {
            header = header
                .child(el().w(2.0).h_full().a11y_hidden())
                .child(
                    icon_control(&icons::CHEVRON_LEFT, "Workspace back")
                        .disabled(s.workspace_index == 0)
                        .on_press(|s: &mut State| s.navigate(-1))
                        .build(k)
                        .key("header-workspace-back"),
                )
                .child(
                    icon_control(&icons::CHEVRON_RIGHT, "Workspace forward")
                        .disabled(s.workspace_index.saturating_add(1) >= s.workspace_history.len())
                        .on_press(|s: &mut State| s.navigate(1))
                        .build(k)
                        .key("header-workspace-forward"),
                )
                .child(el().w(4.0).h_full().a11y_hidden());
        }
    }

    if s.view == View::Terminal {
        header = header.child(
            terminal::header_tabs(s, p, k)
                .key("header-tabs")
                .grow(1.0)
                .min_w(0.0)
                .h_full(),
        );
        let dirty_count = s.git.as_ref().map_or(0, |git| git.files.len());
        let git_btn = icon_control(&icons::LAYOUT_RIGHT, "Git changes (⌘⇧G)")
            .shortcut("cmd+shift+g")
            .pressed(s.data.preferences.git_open)
            .on_press(|s: &mut State| {
                s.refresh_git();
                s.preferences(|prefs| prefs.git_open = !prefs.git_open);
            })
            .build(k)
            .key("git-toggle");
        header = header
            .child(
                icon_button(
                    k,
                    &icons::OUTLINE_DOTS,
                    "Workspace actions",
                    panels::toolbar_menu,
                )
                .key("workspace-menu"),
            )
            .child(if dirty_count > 0 && !compact {
                row()
                    .key("git-toggle-wrap")
                    .center_y()
                    .gap(2.0)
                    .child(git_btn)
                    .child(
                        Badge::new(dirty_count.to_string())
                            .variant(BadgeVariant::Warning)
                            .mono()
                            .non_live()
                            .build(k),
                    )
            } else {
                git_btn
            });
    } else {
        let (title_icon, title_text) = match s.view {
            View::Tasks => (&icons::CHECKLIST, "Tasks"),
            View::Settings => (&icons::SETTINGS_GEAR, "Settings"),
            View::Control => (&icons::STATUS, "Control Center"),
            View::Terminal => (&icons::TERMINAL, "Terminal"),
        };
        header = header
            .child(
                row()
                    .key("header-title")
                    .center_y()
                    .gap(6.0)
                    .pl(6.0)
                    .grow(1.0)
                    .min_w(0.0)
                    .child(mark(title_icon, p.quiet))
                    .child(label(title_text, 12.5, 600.0, p.ink_bright).truncate()),
            )
            .child(
                icon_control(&icons::MAGNIFYING_GLASS, "Command palette (⌘K)")
                    .shortcut("cmd+k")
                    .on_press(|s: &mut State| s.dialog = Some(Dialog::new(Form::Palette, &[""])))
                    .build(k)
                    .key("command-palette"),
            );
    }

    header
}
