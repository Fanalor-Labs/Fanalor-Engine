//! What each row of the options screen says, in the current language: each
//! of the engine's words looked up in the game's table by a key of the
//! engine's (`options.windowed`), its English when the table lacks it —
//! the list is in docs/guide/05-ui.md and decision d161.

use fanalor_scene::locale::fill;
use fanalor_scene::Locale;

use crate::graphics::GraphicsQuality;
use crate::input::{ActionMap, BindingKind};
use crate::window::Fullscreen;

/// `move_left` as a person reads it: `Move left`.
pub(super) fn humanize(name: &str) -> String {
    let words = name.replace(['_', '-'], " ");
    let mut chars = words.trim().chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// The table's string for `key` with its places filled, else `english`'s.
fn say(locale: &Locale, key: &str, english: &str, values: &[(&str, &str)]) -> String {
    fill(locale.text_or(key, english), values)
}

/// A bus as its volume row names it: `options.bus.<bus>`, else the bus's
/// own name as words.
pub(super) fn bus(locale: &Locale, bus: &str) -> String {
    let english = humanize(bus);
    locale
        .text_or(&format!("options.bus.{bus}"), &english)
        .to_owned()
}

/// An action as its row names it: `options.action.<action>`, else
/// `title` — what the game called it, or its name as words.
pub(super) fn action(locale: &Locale, action: &str, title: &str) -> String {
    locale
        .text_or(&format!("options.action.{action}"), title)
        .to_owned()
}

/// A display mode as the dropdown lists it.
pub(super) fn mode(locale: &Locale, mode: Fullscreen) -> String {
    match mode {
        Fullscreen::Windowed => locale.text_or("options.windowed", "Windowed").to_owned(),
        Fullscreen::Borderless => locale
            .text_or("options.fullscreen", "Fullscreen")
            .to_owned(),
        Fullscreen::Exclusive(mode) => say(
            locale,
            "options.exclusive",
            "Exclusive {width} × {height} at {hz} Hz",
            &[
                ("width", &mode.width.to_string()),
                ("height", &mode.height.to_string()),
                ("hz", &format!("{:.0}", mode.refresh_hz())),
            ],
        ),
    }
}

/// A window size as the dropdown lists it: numbers, in no language.
pub(super) fn size((width, height): (u32, u32)) -> String {
    format!("{width} × {height}")
}

/// What the resolution dropdown says where the size is not the game's.
pub(super) fn size_set_by_page(locale: &Locale) -> String {
    locale
        .text_or("options.set_by_page", "Set by the page")
        .to_owned()
}

/// `Graphics: high`: the whole row, as the dropdown has no label beside it.
pub(super) fn quality(locale: &Locale, quality: GraphicsQuality) -> String {
    let (key, english) = match quality {
        GraphicsQuality::Low => ("options.quality_low", "Graphics: low"),
        GraphicsQuality::Medium => ("options.quality_medium", "Graphics: medium"),
        GraphicsQuality::High => ("options.quality_high", "Graphics: high"),
    };
    locale.text_or(key, english).to_owned()
}

pub(super) fn vsync(locale: &Locale, on: bool, can_change: bool) -> String {
    let (key, english) = match (can_change, on) {
        (false, _) => ("options.vsync_browser", "VSync: the browser's"),
        (true, true) => ("options.vsync_on", "VSync: on"),
        (true, false) => ("options.vsync_off", "VSync: off"),
    };
    locale.text_or(key, english).to_owned()
}

/// `Music 80%`.
pub(super) fn volume(locale: &Locale, bus_name: &str, volume: f32) -> String {
    say(
        locale,
        "options.volume",
        "{bus} {percent}%",
        &[
            ("bus", &bus(locale, bus_name)),
            ("percent", &percent(volume.clamp(0.0, 1.0))),
        ],
    )
}

/// `HUD size 125%`.
pub(super) fn hud_size(locale: &Locale, scale: f32) -> String {
    say(
        locale,
        "options.hud_size",
        "HUD size {percent}%",
        &[("percent", &percent(scale))],
    )
}

/// `0.8` as `80`.
fn percent(fraction: f32) -> String {
    format!("{:.0}", fraction * 100.0)
}

/// `Jump: Space / Pad South`, and the titles of the other listed actions
/// sharing either of those, for the row to show the clash. `listed` is
/// each listed action and its title, as the row shows it.
pub(super) fn binding<'a>(
    locale: &Locale,
    map: &ActionMap,
    action: &str,
    title: &str,
    listed: &[(&'a str, &'a str)],
) -> (String, Vec<&'a str>) {
    let names: Vec<&str> = listed.iter().map(|(name, _)| *name).collect();
    let mut clashes = Vec::new();
    let mut shown = Vec::new();
    for kind in [BindingKind::KeyboardMouse, BindingKind::Gamepad] {
        let Some(binding) = map.first_of_kind(action, kind) else {
            shown.push(locale.text_or("options.unbound", "—").to_owned());
            continue;
        };
        shown.push(binding.label(locale));
        for other in map.conflicts(action, binding, names.iter().copied()) {
            if let Some((_, other_title)) = listed.iter().find(|(name, _)| *name == other) {
                if !clashes.contains(other_title) {
                    clashes.push(*other_title);
                }
            }
        }
    }
    let or = locale.text_or("options.joiner.or", " / ");
    let row = say(
        locale,
        "options.binding",
        "{action}: {controls}",
        &[("action", title), ("controls", &shown.join(or))],
    );
    if clashes.is_empty() {
        return (row, clashes);
    }
    let list = locale.text_or("options.joiner.list", ", ");
    let text = say(
        locale,
        "options.clash",
        "{row}  (also {actions})",
        &[("row", &row), ("actions", &clashes.join(list))],
    );
    (text, clashes)
}

/// The row waiting for a control to bind.
pub(super) fn waiting(locale: &Locale, title: &str) -> String {
    say(
        locale,
        "options.waiting",
        "{action}: press a key… (Esc cancels)",
        &[("action", title)],
    )
}

#[cfg(test)]
mod tests {
    use winit::keyboard::KeyCode;

    use super::*;
    use crate::input::{Binding, PadButton};

    #[test]
    fn names_read_as_words() {
        assert_eq!(humanize("move_left"), "Move left");
        assert_eq!(humanize("sfx"), "Sfx");
        assert_eq!(humanize(""), "");
    }

    #[test]
    fn a_binding_row_shows_both_kinds_and_its_clashes() {
        let mut map = ActionMap::new();
        map.bind("jump", Binding::Key(KeyCode::Space));
        map.bind("jump", Binding::Pad(PadButton::South));
        map.bind("left", Binding::Key(KeyCode::KeyA));
        let listed = [("jump", "Jump"), ("left", "Move left")];
        let english = Locale::default();
        let (text, clashes) = binding(&english, &map, "jump", "Jump", &listed);
        assert_eq!(text, "Jump: Space / Pad South");
        assert!(clashes.is_empty());

        map.assign("jump", Binding::Key(KeyCode::KeyA));
        let (text, clashes) = binding(&english, &map, "jump", "Jump", &listed);
        assert_eq!(text, "Jump: A / Pad South  (also Move left)");
        assert_eq!(clashes, vec!["Move left"]);
        let (text, _) = binding(&english, &map, "left", "Move left", &listed);
        assert_eq!(text, "Move left: A / —  (also Jump)");
    }
}
