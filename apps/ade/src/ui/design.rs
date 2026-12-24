use super::*;
use rune_kit::{
    Badge, BadgeVariant, ControlSize, Divider, IconButton, IconButtonVariant, Keybind,
    KeybindVariant, StateColors, TextInput,
};

/// Single unified titlebar/tabbar band height matching Orca's compact desktop chrome.
pub(super) const CHROME_HEIGHT: f32 = 38.0;

pub(super) static PIN: rune::Icon = rune::Icon {
    name: "orbit-pin",
    view: 16.0,
    body: r#"<path d="M6 2.5H10L9 4.5V7L11.5 9.5V10.5H4.5V9.5L7 7V4.5L6 2.5Z" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round"/><path d="M8 10.5V14.5" stroke="currentColor" stroke-linecap="round"/>"#,
};

pub(super) static FOLDER_PLUS: rune::Icon = rune::Icon {
    name: "orbit-folder-plus",
    view: 16.0,
    body: r#"<path d="M2.25 4.25C2.25 3.7 2.7 3.25 3.25 3.25H6.15L7.65 4.75H12.75C13.3 4.75 13.75 5.2 13.75 5.75V12C13.75 12.55 13.3 13 12.75 13H3.25C2.7 13 2.25 12.55 2.25 12V4.25Z" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linejoin="round"/><path d="M8 7V11M6 9H10" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linecap="round"/>"#,
};

/// Orbit mark from `assets/prod/logo.svg` as a monochrome Rune icon.
/// Kept on the glyph-atlas path (alpha mask + GPU tint) so it renders without the
/// `svg` (multi-colour) feature and without runtime image decoding.
pub(super) static ORBIT_MARK: rune::Icon = rune::Icon {
    name: "orbit-mark",
    view: 128.0,
    body: r#"<path d="M 96.841 55.200 A 34.0 34.0 0 1 1 72.800 31.159" fill="none" stroke="currentColor" stroke-width="10.5" stroke-linecap="round"/><circle cx="64" cy="64" r="11.5" fill="currentColor"/><circle cx="88.04" cy="39.96" r="7.2" fill="currentColor"/>"#,
};

/// Orbit brand tile (`logo.svg` background + mark) for empty states.
/// Uses the shared logo colors so it looks the same in dark and light themes.
pub(super) fn brand_logo(size: f32) -> El {
    el().size(size, size)
        .radius(size * (24.0 / 128.0))
        .fill(Color::srgb(0x0A0A0C))
        .center()
        .child(rune::icon(&ORBIT_MARK, size).color(Color::WHITE))
}

pub(super) struct Palette {
    pub dark: bool,
    pub canvas: Color,
    pub surface: Color,
    pub elevated: Color,
    pub input_bg: Color,
    pub selected: Color,
    pub nav_active: Color,
    pub hover: Color,
    pub rule: Color,
    pub rule_subtle: Color,
    pub ink: Color,
    pub ink_bright: Color,
    pub quiet: Color,
    pub faint: Color,
    pub accent: Color,
    pub accent_solid: Color,
    pub green: Color,
    pub amber: Color,
    pub red: Color,
}

impl Palette {
    /// VS Code Dark Modern and Orbit Light workspace colors.
    pub fn new(dark: bool) -> Self {
        let [
            canvas,
            surface,
            elevated,
            input_bg,
            selected,
            nav_active,
            hover,
            rule,
            ink,
            ink_bright,
            quiet,
            faint,
            accent,
            accent_solid,
            green,
            amber,
            red,
        ] = if dark {
            [
                0x1f1f1f, // --color-canvas (VS Code Dark Modern editor/terminal)
                0x181818, // --color-surface (sidebar / titlebar / statusbar)
                0x252526, // --context-bg (dialogs / popovers / menus)
                0x212121, // --search-bg (recessed search field)
                0x2d2d2d, // --selected
                0x343434, // --sidebar-nav-active-bg
                0x252525, // --sidebar-nav-hover-bg
                0x2b2b2b, // --color-border
                0xcccccc, // --color-foreground
                0xe5e5e5, // bright active text / terminal foreground
                0x9d9d9d, // --color-muted
                0x6e6e6e, // subtle dim icons / timestamps
                0x4ea4f5, // readable accent ink/icon on #1f1f1f
                0x0078d4, // --color-accent (VS Code Dark Modern solid blue)
                0x23d18b, // --color-success
                0xcca700, // --color-warning
                0xf14c4c, // --color-danger
            ]
        } else {
            [
                0xffffff, // --color-canvas
                0xf8f8f9, // --color-surface
                0xf2f4f8, // --context-bg
                0xececef, // --search-bg
                0xe7e8eb, // --selected
                0xe7e8eb, // --sidebar-nav-active-bg
                0xeceef1, // --sidebar-nav-hover-bg
                0xe2e4e8, // --color-border
                0x212328, // --color-foreground
                0x111318, // bright active text
                0x676b74, // --color-muted
                0x858a94, // subtle dim icons / timestamps
                0x265ad9, // --color-accent
                0x265ad9, // --color-accent
                0x19896c, // --color-success
                0x9b5817, // --color-warning
                0xae3434, // --color-danger
            ]
        }
        .map(Color::srgb);
        let rule_subtle = rule.alpha(if dark { 0.65 } else { 0.72 });
        Self {
            dark,
            canvas,
            surface,
            elevated,
            input_bg,
            selected,
            nav_active,
            hover,
            rule,
            rule_subtle,
            ink,
            ink_bright,
            quiet,
            faint,
            accent,
            accent_solid,
            green,
            amber,
            red,
        }
    }

    pub fn kit(&self) -> Kit {
        let mut kit = Kit::neutral(self.dark);
        let dark = self.dark;
        let state = |fg: Color| StateColors {
            bg: fg.alpha(if dark { 0.14 } else { 0.10 }),
            fg,
            border: fg.alpha(if dark { 0.34 } else { 0.28 }),
            icon: fg,
        };
        let c = &mut kit.c;
        c.page = self.canvas;
        c.bg_base = self.canvas;
        c.bg_deep = self.surface;
        c.layer_01 = self.surface;
        c.layer_02 = self.input_bg;
        c.layer_03 = self.hover;
        c.layer_04 = self.nav_active;

        c.surface_base = self.canvas;
        c.surface_weak = self.input_bg;
        c.surface_hover = self.hover;
        c.surface_raised = self.elevated;
        c.surface_raised_base = self.elevated;
        c.surface_raised_hover = self.selected;
        c.surface_float = self.elevated;
        c.surface_disabled = self.surface;

        c.bg_button_neutral = self.elevated;
        c.bg_contrast = self.accent_solid;
        c.bg_icon_button_contrast = self.accent_solid;
        c.bg_accent = self.accent_solid;
        c.submit_fg = Color::WHITE;
        c.submit_icon = Color::WHITE;
        c.submit_hover = Color::WHITE.alpha(0.10);
        c.submit_highlight = Color::WHITE.alpha(0.18);
        c.contrast_hover = Color::WHITE.alpha(0.10);
        c.contrast_pressed = Color::WHITE.alpha(0.18);
        c.text_contrast = Color::WHITE;
        c.icon_contrast = Color::WHITE;
        c.text_invert_strong = Color::WHITE;
        c.std_icon_invert = Color::WHITE;

        c.text_base = self.ink;
        c.text_strong = self.ink_bright;
        c.std_text = self.ink;
        c.text_muted = self.quiet;
        c.text_weak = self.quiet;
        c.text_faint = self.faint;
        c.text_accent = self.accent;

        c.icon_base = self.ink;
        c.std_icon_strong = self.ink_bright;
        c.icon_muted = self.quiet;
        c.std_icon = self.quiet;
        c.icon_faint = self.faint;
        c.icon_weaker = self.faint;
        c.icon_accent = self.accent;

        c.border_muted = self.rule;
        c.border_base = self.rule;
        c.border_weak = self.rule_subtle;
        c.border_strong = if dark {
            Color::srgb(0x3c3c3c)
        } else {
            Color::srgb(0xcbd0d8)
        };
        c.border_hover = if dark {
            Color::srgb(0x4a4a4a)
        } else {
            Color::srgb(0xb4bac4)
        };
        c.border_active = self.accent_solid;
        c.border_focus = self.accent_solid;
        c.border_disabled = self.rule_subtle;
        c.std_border = self.rule;

        c.hover = if dark {
            Color::WHITE.alpha(0.06)
        } else {
            Color::BLACK.alpha(0.04)
        };
        c.pressed = if dark {
            Color::WHITE.alpha(0.11)
        } else {
            Color::BLACK.alpha(0.08)
        };
        c.scrim = if dark {
            Color::srgba(0x00000088)
        } else {
            Color::srgba(0x161f2e52)
        };

        c.success = state(self.green);
        c.warning = state(self.amber);
        c.danger = state(self.red);
        c.info = state(self.accent);
        kit
    }
}

pub(super) fn icon_button(
    k: &Kit,
    glyph: &'static rune::Icon,
    name: &str,
    action: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    icon_control(glyph, name).on_press(action).build(k)
}

pub(super) fn icon_control(glyph: &'static rune::Icon, name: &str) -> IconButton {
    IconButton::new(glyph)
        .label(name)
        .help(name)
        .variant(IconButtonVariant::GhostMuted)
        .control_size(ControlSize::Small)
        .press_on_return(true)
}

pub(super) fn small_action(
    k: &Kit,
    glyph: &'static rune::Icon,
    name: &str,
    action: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    icon_control(glyph, name)
        .side(24.0)
        .on_press(action)
        .build(k)
}

pub(super) fn outline_button(
    k: &Kit,
    name: impl Into<String>,
    action: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    Button::new(name)
        .variant(ButtonVariant::Outline)
        .control_size(ControlSize::Small)
        .on_press(action)
        .press_on_return(true)
        .build(k)
}

pub(super) fn danger_button(
    k: &Kit,
    name: impl Into<String>,
    action: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    Button::new(name)
        .variant(ButtonVariant::Danger)
        .on_press(action)
        .press_on_return(true)
        .build(k)
}

pub(super) fn search_field(
    k: &Kit,
    name: &str,
    edit: &TextEdit,
    access: impl for<'a> Fn(&'a mut State) -> &'a mut TextEdit + 'static,
) -> El {
    TextInput::new(edit)
        .label(name)
        .placeholder(name)
        .width(None)
        .leading(rune::icon(&icons::MAGNIFYING_GLASS, 13.5).color(k.c.icon_faint))
        .on_edit(access)
        .build(k)
}

pub(super) fn badge(k: &Kit, text: impl Into<String>, variant: BadgeVariant) -> El {
    Badge::new(text).variant(variant).non_live().build(k)
}

pub(super) fn divider_h(k: &Kit) -> El {
    Divider::horizontal().build(k)
}

pub(super) fn divider_v(k: &Kit) -> El {
    Divider::vertical().build(k).h(14.0).mx(3.0)
}

pub(super) fn mark(icon: &'static rune::Icon, ink: Color) -> El {
    el().size(16.0, 16.0)
        .center()
        .child(rune::icon(icon, 14.0).color(ink))
}

pub(super) fn provider_glyph(name: &str) -> &'static rune::Icon {
    match name {
        "codex" => rune_theme_opencode::provider_icons::named("openai"),
        "claude" => rune_theme_opencode::provider_icons::named("claude-agent"),
        "opencode" => rune_theme_opencode::provider_icons::named("opencode"),
        "antigravity" => Some(&icons::WORKSPACE_ISOLATED),
        _ => Some(&icons::TERMINAL),
    }
    .unwrap_or(&icons::TERMINAL)
}

/// Converts an Orbit shortcut chord like `"Mod+Shift+D"` into Rune `Keybind` keycaps.
pub(super) fn keycaps(k: &Kit, chord: &str, variant: KeybindVariant) -> El {
    let tokens: Vec<String> = chord
        .split('+')
        .filter(|part| !part.is_empty())
        .map(|part| match part {
            "Mod" => "⌘".into(),
            "Ctrl" => "⌃".into(),
            "Alt" => "⌥".into(),
            "Shift" => "⇧".into(),
            "Enter" => "↵".into(),
            "Escape" => "Esc".into(),
            "ArrowLeft" => "←".into(),
            "ArrowRight" => "→".into(),
            "ArrowUp" => "↑".into(),
            "ArrowDown" => "↓".into(),
            "Backspace" => "⌫".into(),
            other => other.to_owned(),
        })
        .collect();
    Keybind::new(&tokens).variant(variant).build(k)
}

pub(super) use rune_theme_opencode::icons;
