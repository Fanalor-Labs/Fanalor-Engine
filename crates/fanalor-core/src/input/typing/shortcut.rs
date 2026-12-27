//! Which keys copy, cut and paste: the platform's, by the letter the
//! player's layout gives them.

use fanalor_scene::ui::text_field::ClipboardKey;
use winit::keyboard::KeyCode;

/// The modifiers held.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Held {
    pub(super) shift: bool,
    pub(super) ctrl: bool,
    pub(super) alt: bool,
    pub(super) logo: bool,
}

/// Where the platform has its clipboard's keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Keys {
    /// Windows and Linux: Ctrl, and Insert's and Delete's.
    Ctrl,
    /// macOS: Cmd alone. Ctrl+V is a page down there, and Shift+Delete a
    /// Delete.
    Cmd,
    /// A browser, which may be on either.
    Either,
}

const KEYS: Keys = if cfg!(target_arch = "wasm32") {
    Keys::Either
} else if cfg!(target_os = "macos") {
    Keys::Cmd
} else {
    Keys::Ctrl
};

/// The clipboard key `code` is with `held`, if it is one; `text` is what it
/// types without them.
pub(super) fn clipboard_key(held: Held, code: KeyCode, text: Option<&str>) -> Option<ClipboardKey> {
    clipboard_key_on(KEYS, held, code, text)
}

fn clipboard_key_on(
    keys: Keys,
    held: Held,
    code: KeyCode,
    text: Option<&str>,
) -> Option<ClipboardKey> {
    if held.alt {
        // AltGr is reported as Ctrl+Alt by some layouts: it types.
        return None;
    }
    if keys != Keys::Cmd && !held.logo {
        let key = match (code, held.shift, held.ctrl) {
            (KeyCode::Insert, true, false) => Some(ClipboardKey::Paste),
            (KeyCode::Insert, false, true) => Some(ClipboardKey::Copy),
            (KeyCode::Delete, true, false) => Some(ClipboardKey::CutOrDelete),
            _ => None,
        };
        if key.is_some() {
            return key;
        }
    }
    let command = match keys {
        Keys::Ctrl => held.ctrl,
        Keys::Cmd => held.logo,
        Keys::Either => held.ctrl || held.logo,
    };
    if !command {
        return None;
    }
    [
        ('c', KeyCode::KeyC, ClipboardKey::Copy),
        ('x', KeyCode::KeyX, ClipboardKey::Cut),
        ('v', KeyCode::KeyV, ClipboardKey::Paste),
    ]
    .into_iter()
    .find(|&(letter, place, _)| is_letter(letter, text, code == place))
    .map(|(_, _, key)| key)
}

/// Whether a key is `letter`'s: by what the layout types with it — a Dvorak
/// V is where a QWERTY has its full stop — or, where the layout types no
/// Latin there (Cyrillic, Greek) or `text` is not known, by whether it is
/// `in_place`, where a QWERTY keyboard has the letter.
pub(crate) fn is_letter(letter: char, text: Option<&str>, in_place: bool) -> bool {
    let mut typed = text.unwrap_or("").chars();
    match (typed.next(), typed.next()) {
        (Some(c), None) if c.is_ascii_graphic() => c.eq_ignore_ascii_case(&letter),
        _ => in_place,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Held = Held {
        shift: false,
        ctrl: false,
        alt: false,
        logo: false,
    };
    const CTRL: Held = Held { ctrl: true, ..NONE };
    const CMD: Held = Held { logo: true, ..NONE };
    const SHIFT: Held = Held {
        shift: true,
        ..NONE
    };

    #[test]
    fn each_platform_has_its_own_modifier() {
        let v = |keys, held| clipboard_key_on(keys, held, KeyCode::KeyV, Some("v"));
        let paste = Some(ClipboardKey::Paste);
        assert_eq!(v(Keys::Ctrl, CTRL), paste);
        assert_eq!(v(Keys::Ctrl, CMD), None);
        assert_eq!(v(Keys::Cmd, CMD), paste);
        assert_eq!(v(Keys::Cmd, CTRL), None);
        assert_eq!(v(Keys::Either, CTRL), paste);
        assert_eq!(v(Keys::Either, CMD), paste);
        for keys in [Keys::Ctrl, Keys::Cmd, Keys::Either] {
            assert_eq!(v(keys, NONE), None);
            assert_eq!(v(keys, SHIFT), None);
        }
        // Ctrl+Shift+V, paste as plain text: every paste here is.
        let plain = Held {
            shift: true,
            ..CTRL
        };
        assert_eq!(v(Keys::Ctrl, plain), paste);
        // AltGr, where it comes as both.
        let alt_gr = Held { alt: true, ..CTRL };
        assert_eq!(v(Keys::Ctrl, alt_gr), None);
    }

    #[test]
    fn insert_and_delete_are_the_older_keys_but_on_macos() {
        let on = |keys, held, code| clipboard_key_on(keys, held, code, None);
        for (held, code, key) in [
            (SHIFT, KeyCode::Insert, ClipboardKey::Paste),
            (CTRL, KeyCode::Insert, ClipboardKey::Copy),
            (SHIFT, KeyCode::Delete, ClipboardKey::CutOrDelete),
        ] {
            assert_eq!(on(Keys::Ctrl, held, code), Some(key));
            assert_eq!(on(Keys::Cmd, held, code), None);
        }
        assert_eq!(on(Keys::Ctrl, NONE, KeyCode::Delete), None);
        assert_eq!(on(Keys::Ctrl, CTRL, KeyCode::Delete), None, "a word");
    }

    #[test]
    fn the_letter_is_the_layout_s() {
        let on = |code, text| clipboard_key_on(Keys::Ctrl, CTRL, code, text);
        // Dvorak: V is typed by the full stop's key, and V's types K.
        assert_eq!(on(KeyCode::Period, Some("v")), Some(ClipboardKey::Paste));
        assert_eq!(on(KeyCode::KeyV, Some("k")), None);
        assert_eq!(on(KeyCode::KeyX, Some("X")), Some(ClipboardKey::Cut));
        // Russian: no Latin letters, so where a QWERTY has them.
        assert_eq!(on(KeyCode::KeyV, Some("м")), Some(ClipboardKey::Paste));
        assert_eq!(on(KeyCode::KeyC, None), Some(ClipboardKey::Copy));
        assert_eq!(on(KeyCode::KeyC, Some("\u{3}")), Some(ClipboardKey::Copy));
    }
}
