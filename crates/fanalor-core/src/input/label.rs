//! A binding as a player reads it: `J`, `Up`, `Mouse Left`, `Pad South`,
//! `Mouse X+` — what a rebinding list and a "press J to jump" prompt show —
//! in English, or in the current language by a key of the engine's.

use std::fmt;

use fanalor_scene::Locale;

use super::binding::{Binding, Direction, TouchZone};

impl fmt::Display for Binding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Key(code) => {
                let name = format!("{code:?}");
                let short = name
                    .strip_prefix("Key")
                    .or_else(|| name.strip_prefix("Digit"))
                    .or_else(|| name.strip_prefix("Arrow"))
                    .filter(|rest| !rest.is_empty())
                    .unwrap_or(&name);
                f.write_str(short)
            }
            Self::Mouse(button) => write!(f, "Mouse {button:?}"),
            Self::Pad(button) => write!(f, "Pad {button:?}"),
            Self::PadAxis(axis, direction) => write!(f, "Pad {axis:?}{}", sign(*direction)),
            Self::Touch(zone, dir) => write!(f, "Touch {} {dir:?}", Zone(*zone)),
            Self::MouseMotion {
                axis, direction, ..
            } => write!(f, "Mouse {axis:?}{}", sign(*direction)),
            Self::TouchDrag {
                zone,
                axis,
                direction,
                ..
            } => write!(f, "Drag {} {axis:?}{}", Zone(*zone), sign(*direction)),
        }
    }
}

impl Binding {
    /// The key a string table names this control under: `key.` and its
    /// English name ([`Display`](fmt::Display)) in snake_case — `key.space`,
    /// `key.j`, `key.up`, `key.shift_left`, `key.mouse_left`,
    /// `key.pad_south`, `key.pad_left_stick_x-`.
    pub fn locale_key(&self) -> String {
        let english = self.to_string();
        let mut key = String::with_capacity(english.len() + 8);
        key.push_str("key.");
        let mut after_lower = false;
        for c in english.chars() {
            if c == ' ' {
                key.push('_');
                after_lower = false;
            } else if c.is_uppercase() {
                if after_lower {
                    key.push('_');
                }
                key.extend(c.to_lowercase());
                after_lower = false;
            } else {
                key.push(c);
                after_lower = c.is_lowercase() || c.is_ascii_digit();
            }
        }
        key
    }

    /// This control as a player of `locale`'s language reads it: the
    /// table's string for its [`locale_key`](Self::locale_key), else its
    /// English name — what a rebinding row and a "press J to jump" prompt
    /// show. A table that lacks it is no warning.
    pub fn label(&self, locale: &Locale) -> String {
        let english = self.to_string();
        locale.text_or(&self.locale_key(), &english).to_owned()
    }
}

/// A touch zone by its name, or an area by its rectangle in percent:
/// `BottomLeft`, `Area 75,55 20x35`.
struct Zone(TouchZone);

impl fmt::Display for Zone {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            TouchZone::Area {
                left,
                top,
                width,
                height,
            } => write!(f, "Area {left},{top} {width}x{height}"),
            named => write!(f, "{named:?}"),
        }
    }
}

/// `+` or `-`, after an axis.
fn sign(direction: Direction) -> char {
    match direction {
        Direction::Positive => '+',
        Direction::Negative => '-',
    }
}

#[cfg(test)]
mod tests {
    use winit::event::MouseButton;
    use winit::keyboard::KeyCode;

    use super::*;
    use crate::input::{PadAxis, PadButton};

    #[test]
    fn a_binding_reads_as_its_control() {
        let label = |b: Binding| b.to_string();
        assert_eq!(label(Binding::Key(KeyCode::KeyJ)), "J");
        assert_eq!(label(Binding::Key(KeyCode::Digit1)), "1");
        assert_eq!(label(Binding::Key(KeyCode::ArrowUp)), "Up");
        assert_eq!(label(Binding::Key(KeyCode::Space)), "Space");
        assert_eq!(label(Binding::Mouse(MouseButton::Left)), "Mouse Left");
        assert_eq!(label(Binding::Pad(PadButton::South)), "Pad South");
        assert_eq!(
            label(Binding::PadAxis(PadAxis::LeftStickX, Direction::Negative)),
            "Pad LeftStickX-"
        );
        let look = Binding::MouseMotion {
            axis: crate::input::MouseAxis::Y,
            direction: Direction::Positive,
            scale: 0.002,
        };
        assert_eq!(label(look), "Mouse Y+");
        use crate::input::TouchDir;
        let stick = Binding::Touch(TouchZone::BottomLeft, TouchDir::Right);
        assert_eq!(label(stick), "Touch BottomLeft Right");
        let jump = TouchZone::Area {
            left: 75,
            top: 55,
            width: 20,
            height: 35,
        };
        assert_eq!(
            label(Binding::Touch(jump, TouchDir::Hold)),
            "Touch Area 75,55 20x35 Hold"
        );
        let look = Binding::TouchDrag {
            zone: TouchZone::RightHalf,
            axis: crate::input::MouseAxis::X,
            direction: Direction::Negative,
            scale: 1.0,
        };
        assert_eq!(label(look), "Drag RightHalf X-");
    }

    #[test]
    fn a_control_s_key_is_its_english_name_in_snake_case() {
        let key = |b: Binding| b.locale_key();
        assert_eq!(key(Binding::Key(KeyCode::Space)), "key.space");
        assert_eq!(key(Binding::Key(KeyCode::KeyJ)), "key.j");
        assert_eq!(key(Binding::Key(KeyCode::Digit1)), "key.1");
        assert_eq!(key(Binding::Key(KeyCode::ArrowUp)), "key.up");
        assert_eq!(key(Binding::Key(KeyCode::ShiftLeft)), "key.shift_left");
        assert_eq!(key(Binding::Key(KeyCode::F11)), "key.f11");
        assert_eq!(key(Binding::Mouse(MouseButton::Left)), "key.mouse_left");
        assert_eq!(key(Binding::Pad(PadButton::South)), "key.pad_south");
        assert_eq!(
            key(Binding::PadAxis(PadAxis::LeftStickX, Direction::Negative)),
            "key.pad_left_stick_x-"
        );
    }

    /// The keys a translator writes come from winit's names for keys and
    /// buttons (`KeyCode`'s and `MouseButton`'s `Debug`): an update of winit
    /// that renamed one would orphan its translations, so the ones a game
    /// most likely binds are pinned here.
    #[test]
    fn the_keys_of_common_controls_are_pinned() {
        let pinned = [
            (Binding::Key(KeyCode::Escape), "key.escape"),
            (Binding::Key(KeyCode::Enter), "key.enter"),
            (Binding::Key(KeyCode::Tab), "key.tab"),
            (Binding::Key(KeyCode::Backspace), "key.backspace"),
            (Binding::Key(KeyCode::ShiftRight), "key.shift_right"),
            (Binding::Key(KeyCode::ControlLeft), "key.control_left"),
            (Binding::Key(KeyCode::AltLeft), "key.alt_left"),
            (Binding::Key(KeyCode::ArrowLeft), "key.left"),
            (Binding::Key(KeyCode::ArrowDown), "key.down"),
            (Binding::Key(KeyCode::KeyW), "key.w"),
            (Binding::Key(KeyCode::Digit0), "key.0"),
            (Binding::Key(KeyCode::F1), "key.f1"),
            (Binding::Key(KeyCode::Numpad1), "key.numpad1"),
            (Binding::Key(KeyCode::NumpadEnter), "key.numpad_enter"),
            (Binding::Mouse(MouseButton::Right), "key.mouse_right"),
            (Binding::Mouse(MouseButton::Middle), "key.mouse_middle"),
            (Binding::Pad(PadButton::Start), "key.pad_start"),
            (Binding::Pad(PadButton::LeftTrigger), "key.pad_left_trigger"),
        ];
        for (binding, expected) in pinned {
            assert_eq!(binding.locale_key(), expected, "{binding:?}");
        }
    }

    #[test]
    fn a_control_is_named_by_the_table_else_in_english() {
        let root = fanalor_testkit::scratch_root();
        let dir = root.join(fanalor_scene::locale::LOCALE_DIR);
        std::fs::create_dir_all(&dir).expect("the locale folder");
        std::fs::write(
            dir.join("es.ron"),
            r#"(version: 2, strings: {"key.space": "Espacio", "key.mouse_left": "Ratón izquierdo"})"#,
        )
        .expect("the table");
        let spanish = Locale::open(&*root, "es");
        assert_eq!(Binding::Key(KeyCode::Space).label(&spanish), "Espacio");
        assert_eq!(
            Binding::Mouse(MouseButton::Left).label(&spanish),
            "Ratón izquierdo"
        );
        assert_eq!(Binding::Pad(PadButton::South).label(&spanish), "Pad South");
        assert_eq!(
            Binding::Key(KeyCode::Space).to_string(),
            "Space",
            "Display stays English"
        );
    }
}
