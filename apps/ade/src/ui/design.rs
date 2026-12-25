use super::*;
use anomaly_rune_ui::{Button, ButtonSize, ButtonTone, StatusPill, Tone, surface};
use rune_kit::{ControlSize, Divider, IconButton, IconButtonVariant, TextInput};

static FONTS: &[&[u8]] = &[
    rune_theme_opencode::FONTS[0],
    rune_theme_opencode::FONTS[1],
    rune_theme_opencode::FONTS[2],
    include_bytes!("../../fonts/JetBrainsMono-Regular.woff2"),
    include_bytes!("../../fonts/JetBrainsMono-SemiBold.woff2"),
];

pub(super) fn fonts() -> &'static [&'static [u8]] {
    FONTS
}

pub(super) fn families() -> (&'static str, &'static str) {
    rune_theme_opencode::FAMILIES
}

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

/// Orbit brand tile (`logo.svg` background + mark) for empty states and About.
pub(super) fn brand_logo(p: Paint, size: f32) -> El {
    el().key("orbit-mark")
        .size(size, size)
        .radius(size * (24.0 / 128.0))
        .continuous_corners()
        .fill(Color::srgb(0x0A0A0C))
        .border_gradient(
            p.hair.max(0.5),
            Color::WHITE.alpha(0.24),
            Color::BLACK.alpha(0.2),
        )
        .center()
        .child(rune::icon(&ORBIT_MARK, size * 0.78).color(Color::WHITE))
        .a11y_hidden()
}

pub(super) fn icon_control(glyph: &'static rune::Icon, name: &str) -> IconButton {
    IconButton::new(glyph)
        .label(name)
        .help(name)
        .variant(IconButtonVariant::GhostMuted)
        .control_size(ControlSize::Regular)
        .press_on_return(true)
}

pub(super) fn icon_button(
    p: Paint,
    glyph: &'static rune::Icon,
    name: &str,
    action: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    icon_control(glyph, name).on_press(action).build(p.k)
}

pub(super) fn small_action(
    p: Paint,
    glyph: &'static rune::Icon,
    name: &str,
    action: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    icon_control(glyph, name)
        .side(24.0)
        .on_press(action)
        .build(p.k)
}

pub(super) fn button(
    p: Paint,
    name: impl Into<String>,
    action: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    shared_button(p, name, ButtonTone::Ghost, ButtonSize::Regular, action)
}

pub(super) fn outline_button(
    p: Paint,
    name: impl Into<String>,
    action: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    shared_button(p, name, ButtonTone::Neutral, ButtonSize::Regular, action)
}

pub(super) fn primary(
    p: Paint,
    name: impl Into<String>,
    action: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    shared_button(p, name, ButtonTone::Primary, ButtonSize::Regular, action)
}

pub(super) fn shared_button(
    p: Paint,
    name: impl Into<String>,
    tone: ButtonTone,
    size: ButtonSize,
    action: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    Button::new(name)
        .tone(tone)
        .size(size)
        .on_press(action)
        .build(p)
}

pub(super) fn search_field(
    p: Paint,
    name: &str,
    edit: &TextEdit,
    access: impl for<'a> Fn(&'a mut State) -> &'a mut TextEdit + 'static,
) -> El {
    TextInput::new(edit)
        .label(name)
        .placeholder(name)
        .width(None)
        .leading(rune::icon(p.k.glyph.search, 14.0).color(p.k.c.icon_faint))
        .on_edit(access)
        .build(p.k)
}

pub(super) fn pill(p: Paint, text: impl Into<String>, tone: Tone) -> El {
    StatusPill::new(text).tone(tone).build(p)
}

pub(super) fn divider_h(p: Paint) -> El {
    Divider::horizontal().build(p.k)
}

pub(super) fn divider_v(p: Paint) -> El {
    Divider::vertical().build(p.k).h(14.0).mx(3.0)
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

/// Orbit shortcut chords are stored as `"Mod+Shift+D"` in SQLite. Rune's `Chord` parser and the
/// shared keycaps accept the same spec; this normalises the stored spelling.
pub(super) fn shortcut_chord_spec(chord: &str) -> String {
    chord
        .split('+')
        .filter(|part| !part.is_empty())
        .map(|part| match part.trim() {
            "Mod" => "mod",
            "Ctrl" => "ctrl",
            "Alt" => "alt",
            "Shift" => "shift",
            "Enter" => "enter",
            "Tab" => "tab",
            "Escape" => "escape",
            "Backspace" => "backspace",
            "ArrowLeft" => "left",
            "ArrowRight" => "right",
            "ArrowUp" => "up",
            "ArrowDown" => "down",
            "PageUp" => "pageup",
            "PageDown" => "pagedown",
            "=" => "equal",
            "-" => "minus",
            "[" => "bracketleft",
            "]" => "bracketright",
            "," => "comma",
            "/" => "slash",
            "Space" => "space",
            other => other,
        })
        .collect::<Vec<_>>()
        .join("+")
}

pub(super) fn parse_chord(spec: &str) -> Option<rune::Chord> {
    shortcut_chord_spec(spec).parse().ok()
}

pub(super) fn parse_shortcut(spec: &str) -> Option<rune::Shortcut> {
    shortcut_chord_spec(spec).parse().ok()
}

/// Serialises a Rune `Shortcut` back to Orbit's stored `"Mod+Shift+D"` chord spelling.
pub(super) fn orbit_shortcut_string(shortcut: &rune::Shortcut) -> String {
    let mac = cfg!(target_os = "macos");
    let mut primary = Vec::new();
    let mut modifiers = Vec::new();
    let mut key = Vec::new();
    for part in shortcut.to_string().split('+') {
        match (part, mac) {
            ("super", true) | ("ctrl", false) => primary.push("Mod".to_owned()),
            ("ctrl", true) | ("super", false) => modifiers.push("Ctrl".to_owned()),
            ("alt", _) => modifiers.push("Alt".to_owned()),
            ("shift", _) => modifiers.push("Shift".to_owned()),
            _ => key.push(orbit_key_label(part)),
        }
    }
    primary
        .into_iter()
        .chain(modifiers)
        .chain(key)
        .collect::<Vec<_>>()
        .join("+")
}

fn orbit_key_label(key: &str) -> String {
    match key {
        "enter" => "Enter".to_owned(),
        "tab" => "Tab".to_owned(),
        "escape" => "Escape".to_owned(),
        "backspace" => "Backspace".to_owned(),
        "left" => "ArrowLeft".to_owned(),
        "right" => "ArrowRight".to_owned(),
        "up" => "ArrowUp".to_owned(),
        "down" => "ArrowDown".to_owned(),
        "pageup" => "PageUp".to_owned(),
        "pagedown" => "PageDown".to_owned(),
        "equal" => "=".to_owned(),
        "minus" => "-".to_owned(),
        "bracketleft" => "[".to_owned(),
        "bracketright" => "]".to_owned(),
        "comma" => ",".to_owned(),
        "slash" => "/".to_owned(),
        "space" => "Space".to_owned(),
        other if other.len() == 1 => other.to_ascii_uppercase(),
        other => other.to_owned(),
    }
}

/// Legacy Orbit chord spelling -> display keycaps (for simple status hints).
pub(super) fn chord_legends(chord: &str) -> Vec<String> {
    parse_shortcut(chord)
        .map(|shortcut| shortcut.keycaps())
        .unwrap_or_else(|| {
            chord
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
                .collect()
        })
}

/// Miniature keycaps for a toolbar hint or empty state.
pub(super) fn keycaps(p: Paint, chord: &str) -> El {
    surface::mini_caps(p, "keys", &chord_legends(chord), 18.0)
}

pub(super) use rune_theme_opencode::icons;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_orbit_shortcuts_parse_with_native_rune_primitives() {
        for (action, chord) in crate::domain::SHORTCUTS {
            assert!(
                parse_chord(chord).is_some(),
                "{action}: {chord:?} did not parse as a Rune Chord"
            );
            let shortcut = parse_shortcut(chord)
                .unwrap_or_else(|| panic!("{action}: {chord:?} did not parse as a Rune Shortcut"));
            let round_trip = orbit_shortcut_string(&shortcut);
            assert_eq!(
                parse_shortcut(&round_trip).as_ref(),
                Some(&shortcut),
                "{action}: {chord:?} serialised as {round_trip:?}"
            );
        }
    }

    #[test]
    fn shifted_symbol_shortcuts_round_trip_as_orbit_spellings() {
        for (orbit, canonical) in [
            ("Mod+Shift+]", "Mod+Shift+]"),
            ("Mod+Shift+[", "Mod+Shift+["),
            ("Mod+=", "Mod+="),
            ("Mod+-", "Mod+-"),
            ("Mod+Shift+D", "Mod+Shift+D"),
            ("Mod+Alt+ArrowLeft", "Mod+Alt+ArrowLeft"),
            ("Ctrl+Tab", "Ctrl+Tab"),
        ] {
            let shortcut = parse_shortcut(orbit).expect(orbit);
            assert_eq!(orbit_shortcut_string(&shortcut), canonical);
            assert_eq!(parse_shortcut(canonical).as_ref(), Some(&shortcut));
        }
    }
}
