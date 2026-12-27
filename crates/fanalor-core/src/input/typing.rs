//! What was typed this frame: text, editing keys and the IME's composition
//! — what a focused text field reads — and the clipboard's keys.

mod shortcut;

use fanalor_scene::ui::text_field::{ClipboardKey, Edit, EditKey, Preedit};
use fanalor_scene::ui::{ClipboardKeys, TextInput};
use winit::keyboard::KeyCode;

#[cfg(target_arch = "wasm32")]
pub(crate) use shortcut::is_letter;
use shortcut::Held;

/// The frame's typing, and the modifiers it was typed with.
///
/// Text comes two ways, as egui-winit takes it: the text a key press
/// produced, and what the IME commits. A press with Ctrl or the logo key
/// held types nothing — it is a shortcut — and neither does one whose text
/// is a control character, which the editing keys cover. Editing keys count
/// their repeats: Backspace held keeps deleting.
///
/// The clipboard's keys — copy, cut and paste, by the keys the platform
/// has them on — are kept beside the text, each where it fell in it
/// ([`clipboard`](Self::clipboard)): a focused text field acts on them. The
/// presses themselves still reach the game's own reads and actions, as a
/// typed letter's do.
#[derive(Clone, Default)]
pub struct Typing {
    input: TextInput,
    clipboard: ClipboardKeys,
    shift: bool,
    ctrl: bool,
    alt: bool,
    logo: bool,
}

/// Never what was typed, which may be a password: whether something was.
impl std::fmt::Debug for Typing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Typing")
            .field("typed", &format_args!("{} bytes", self.input.typed.len()))
            .field("keys", &self.input.keys)
            .field("composing", &self.input.preedit.is_some())
            .field("clipboard", &self.clipboard)
            .field("shift", &self.shift)
            .field("ctrl", &self.ctrl)
            .field("alt", &self.alt)
            .field("logo", &self.logo)
            .finish()
    }
}

impl Typing {
    /// The modifiers now held.
    pub fn on_modifiers(&mut self, shift: bool, ctrl: bool, alt: bool, logo: bool) {
        (self.shift, self.ctrl, self.alt, self.logo) = (shift, ctrl, alt, logo);
    }

    /// A key went down (or repeated, `pressed` either way) with the text it
    /// produced, if any. Releases type nothing.
    pub fn on_key(&mut self, code: KeyCode, pressed: bool, text: Option<&str>) {
        if !pressed {
            return;
        }
        let held = Held {
            shift: self.shift,
            ctrl: self.ctrl,
            alt: self.alt,
            logo: self.logo,
        };
        if let Some(key) = shortcut::clipboard_key(held, code, text) {
            // A browser's paste comes with its text, as an event of its own.
            if key != ClipboardKey::Paste || !cfg!(target_arch = "wasm32") {
                self.clipboard.press(key, &self.input);
            }
            return;
        }
        let shortcut = self.ctrl || self.logo;
        let edit = match code {
            KeyCode::ArrowLeft => Some(Edit::Left),
            KeyCode::ArrowRight => Some(Edit::Right),
            KeyCode::Home => Some(Edit::Home),
            KeyCode::End => Some(Edit::End),
            KeyCode::Backspace => Some(Edit::Backspace),
            KeyCode::Delete => Some(Edit::Delete),
            KeyCode::Enter | KeyCode::NumpadEnter => Some(Edit::Submit),
            // Not with Alt: AltGr is Ctrl+Alt on some layouts, and types ą.
            code if shortcut
                && !self.alt
                && shortcut::is_letter('a', text, code == KeyCode::KeyA) =>
            {
                Some(Edit::SelectAll)
            }
            _ => None,
        };
        if let Some(edit) = edit {
            self.input.keys.push(EditKey {
                edit,
                extend: self.shift,
                // Ctrl on Windows and Linux, Option on macOS.
                word: self.ctrl || self.alt,
            });
            return;
        }
        if let Some(text) = text {
            if !shortcut && !text.is_empty() && !text.chars().any(char::is_control) {
                self.input.typed.push_str(text);
            }
        }
    }

    /// `text` was pasted by something that brings it along, as a browser
    /// does: typed over the focused field's selection, as a paste by the
    /// keys is.
    pub fn on_paste(&mut self, text: &str) {
        self.clipboard
            .press(ClipboardKey::Pasted(text.to_owned()), &self.input);
    }

    /// The IME's composition changed; an empty text clears it.
    pub fn on_preedit(&mut self, text: &str, cursor: Option<(usize, usize)>) {
        self.input.preedit = Some(Preedit {
            text: text.to_owned(),
            cursor,
        });
    }

    /// The IME committed `text`.
    pub fn on_commit(&mut self, text: &str) {
        self.input.typed.push_str(text);
        self.input.preedit = Some(Preedit::default());
    }

    /// The IME went away: whatever it was composing is dropped.
    pub fn on_ime_disabled(&mut self) {
        self.input.preedit = Some(Preedit::default());
    }

    /// This frame's typing, for the controls.
    pub fn text(&self) -> &TextInput {
        &self.input
    }

    /// This frame's clipboard keys, for the controls.
    pub fn clipboard(&self) -> &ClipboardKeys {
        &self.clipboard
    }

    /// Whether shift is held.
    pub fn shift(&self) -> bool {
        self.shift
    }

    /// Clears the frame's typing; the modifiers stay held.
    pub fn end_frame(&mut self) {
        self.input = TextInput::default();
        self.clipboard = ClipboardKeys::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_type_their_text_and_editing_keys_edit() {
        let mut typing = Typing::default();
        typing.on_key(KeyCode::KeyH, true, Some("h"));
        typing.on_key(KeyCode::KeyI, true, Some("i"));
        typing.on_key(KeyCode::KeyI, false, Some("i"));
        typing.on_key(KeyCode::Backspace, true, Some("\u{8}"));
        typing.on_key(KeyCode::Backspace, true, Some("\u{8}"));
        assert_eq!(typing.text().typed, "hi");
        assert_eq!(
            typing.text().keys,
            vec![
                EditKey::plain(Edit::Backspace),
                EditKey::plain(Edit::Backspace)
            ],
            "a repeat deletes again"
        );
        typing.end_frame();
        assert!(typing.text().is_empty());
    }

    #[test]
    fn modifiers_select_by_word_and_shortcuts_type_nothing() {
        let mut typing = Typing::default();
        typing.on_modifiers(true, true, false, false);
        typing.on_key(KeyCode::ArrowLeft, true, None);
        typing.on_key(KeyCode::KeyC, true, Some("c"));
        typing.on_key(KeyCode::KeyA, true, Some("a"));
        assert_eq!(typing.text().typed, "");
        assert_eq!(
            typing.text().keys,
            vec![
                EditKey {
                    edit: Edit::Left,
                    extend: true,
                    word: true
                },
                EditKey {
                    edit: Edit::SelectAll,
                    extend: true,
                    word: true
                },
            ]
        );
    }

    #[test]
    fn a_paste_is_kept_beside_the_text_and_ends_with_the_frame() {
        let mut typing = Typing::default();
        typing.on_paste("invite");
        assert!(!typing.clipboard().is_empty());
        assert!(typing.text().is_empty(), "nothing typed");
        typing.end_frame();
        assert!(typing.clipboard().is_empty());
    }

    #[test]
    fn select_all_is_the_letter_the_layout_has() {
        let mut typing = Typing::default();
        typing.on_modifiers(false, true, false, false);
        // AZERTY: A is typed where a QWERTY has Q, and Q where it has A.
        typing.on_key(KeyCode::KeyA, true, Some("q"));
        assert!(typing.text().keys.is_empty(), "Ctrl+Q");
        typing.on_key(KeyCode::KeyQ, true, Some("a"));
        assert_eq!(typing.text().keys.len(), 1);
        assert_eq!(typing.text().keys[0].edit, Edit::SelectAll);
    }

    /// Polish ą is AltGr+A, which some layouts report as Ctrl+Alt: selecting
    /// all by it, the next letter would wipe the field.
    #[test]
    fn alt_gr_a_selects_nothing() {
        let mut typing = Typing::default();
        typing.on_modifiers(false, true, true, false);
        typing.on_key(KeyCode::KeyA, true, Some("a"));
        typing.on_key(KeyCode::KeyA, true, Some("ą"));
        typing.on_key(KeyCode::KeyA, true, None);
        assert!(typing.text().keys.is_empty());
    }

    #[test]
    fn its_debug_never_shows_what_was_typed() {
        let mut typing = Typing::default();
        typing.on_key(KeyCode::KeyH, true, Some("hunter2"));
        typing.on_preedit("composed", None);
        typing.on_paste("pasted");
        let shown = format!("{typing:?}");
        for text in ["hunter2", "composed", "pasted"] {
            assert!(!shown.contains(text), "{shown}");
        }
        assert!(shown.contains("7 bytes") && shown.contains("6 bytes"));
    }

    #[test]
    fn the_ime_composes_then_commits() {
        let mut typing = Typing::default();
        typing.on_preedit("に", Some((3, 3)));
        assert_eq!(
            typing.text().preedit.as_ref().map(|p| p.text.as_str()),
            Some("に")
        );
        typing.on_commit("日");
        assert_eq!(typing.text().typed, "日");
        assert_eq!(typing.text().preedit, Some(Preedit::default()));
    }
}
