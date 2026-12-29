//! Copy, cut and paste in a field, each where it was pressed among the
//! frame's typing.
//!
//! Beside [`TextInput`] rather than in it: its keys are a closed list a
//! patch cannot add to. See
//! docs/decisions/d166-a-field-copies-and-pastes-by-the-system-s-keys.md.

use super::edit::Edited;
use super::privacy::Privacy;
use super::{Edit, EditKey, TextInput, UiTextField};

/// The most characters one paste leaves in a field that sets no
/// `max_chars`: every one is shaped and laid out while the field shows, and
/// a clipboard may hold a whole file.
pub const MAX_PASTE: usize = 32 * 1024;

/// The clipboard a field copies to and pastes from. The loop hands the
/// game's own; a caller running the controls by hand may bring any.
pub trait UiClipboard {
    /// The text on it; `None` when it holds none, or cannot be read.
    fn text(&mut self) -> Option<String>;

    /// Puts `text` on it. Whether it took it, as far as can be told: a cut
    /// whose copy is refused leaves the text where it was, and one refused
    /// after the answer — a browser's, a Wayland compositor's — does not.
    fn set_text(&mut self, text: &str) -> bool;

    /// [`set_text`](Self::set_text) for a secret, copied from a field marked
    /// [`UiSecretCopy`](super::UiSecretCopy): kept out of clipboard
    /// histories where there is a way to ask. As any text, unless the
    /// clipboard says otherwise.
    fn set_secret_text(&mut self, text: &str) -> bool {
        self.set_text(text)
    }
}

/// What a clipboard key does.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ClipboardKey {
    /// Copies the selection; with none, the clipboard keeps what it has.
    Copy,
    /// Copies the selection and deletes it; with none, does nothing.
    Cut,
    /// Shift+Delete: cuts the selection; with none, it is Delete.
    CutOrDelete,
    /// Types the clipboard's text over the selection.
    Paste,
    /// Types this text over the selection: a paste whose text came with it,
    /// as a browser's does.
    Pasted(String),
}

/// Never the pasted text, which may be a password: how long it is.
impl std::fmt::Debug for ClipboardKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Copy => f.write_str("Copy"),
            Self::Cut => f.write_str("Cut"),
            Self::CutOrDelete => f.write_str("CutOrDelete"),
            Self::Paste => f.write_str("Paste"),
            Self::Pasted(text) => write!(f, "Pasted({} bytes)", text.len()),
        }
    }
}

/// The clipboard keys of a frame, each remembering what of the frame's
/// [`TextInput`] came before it: Ctrl+A then Ctrl+C in one slow frame copies
/// what the first selected.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClipboardKeys {
    presses: Vec<Press>,
}

/// One clipboard key among the frame's typing.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Press {
    /// Bytes of `TextInput::typed` typed before it.
    typed: usize,
    /// How many of `TextInput::keys` were pressed before it.
    keys: usize,
    key: ClipboardKey,
}

impl ClipboardKeys {
    /// `key` was pressed, after everything `typed` holds so far.
    pub fn press(&mut self, key: ClipboardKey, typed: &TextInput) {
        self.presses.push(Press {
            typed: typed.typed.len(),
            keys: typed.keys.len(),
            key,
        });
    }

    /// Whether no clipboard key was pressed.
    pub fn is_empty(&self) -> bool {
        self.presses.is_empty()
    }
}

/// A frame's clipboard keys and the clipboard they act on, for
/// [`UiControls::update_with_clipboard`](crate::UiControls::update_with_clipboard).
pub struct ClipboardInput<'a> {
    keys: &'a ClipboardKeys,
    clipboard: &'a mut dyn UiClipboard,
}

impl<'a> ClipboardInput<'a> {
    /// `keys`, acting on `clipboard`: read only when a paste reaches a
    /// focused field, and then once however many there are.
    pub fn new(keys: &'a ClipboardKeys, clipboard: &'a mut dyn UiClipboard) -> Self {
        Self { keys, clipboard }
    }
}

/// The clipboard through one frame of one field.
struct Board<'a> {
    clipboard: &'a mut dyn UiClipboard,
    /// What the field keeps to itself of what is copied.
    privacy: Privacy,
    /// What it holds, once this frame has read or copied it: a clipboard
    /// may take its time to answer, and a second press asks nothing new.
    held: Option<Option<String>>,
}

impl Board<'_> {
    fn text(&mut self) -> Option<&str> {
        self.held
            .get_or_insert_with(|| self.clipboard.text())
            .as_deref()
    }

    /// Puts `text` on it, if the field gives its text away; whether it did.
    fn copy(&mut self, text: &str) -> bool {
        let copied = match self.privacy {
            Privacy::Open => self.clipboard.set_text(text),
            Privacy::SecretCopy => self.clipboard.set_secret_text(text),
            Privacy::Hidden => false,
        };
        if copied {
            self.held = Some(Some(text.to_owned()));
        }
        copied
    }
}

impl UiTextField {
    /// [`take_measured`](Self::take_measured) with the frame's clipboard
    /// keys, each applied after the typing that came before it; what it
    /// copies as `privacy` says.
    pub(crate) fn take_with_clipboard(
        &mut self,
        input: &TextInput,
        clipboard: &mut ClipboardInput<'_>,
        privacy: Privacy,
        measure: &dyn Fn(&str) -> Option<Vec<f32>>,
    ) -> Edited {
        let mut edited = Edited::default();
        let (mut typed, mut keys) = (0, 0);
        let mut board = Board {
            clipboard: &mut *clipboard.clipboard,
            privacy,
            held: None,
        };
        for press in &clipboard.keys.presses {
            let before = TextInput {
                typed: input.typed.get(typed..press.typed).unwrap_or("").to_owned(),
                keys: input.keys.get(keys..press.keys).unwrap_or(&[]).to_vec(),
                preedit: None,
            };
            edited.add(self.take_private(&before, privacy, measure));
            edited.add(self.press(&press.key, &mut board));
            (typed, keys) = (press.typed, press.keys);
        }
        let rest = TextInput {
            typed: input.typed.get(typed..).unwrap_or("").to_owned(),
            keys: input.keys.get(keys..).unwrap_or(&[]).to_vec(),
            preedit: input.preedit.clone(),
        };
        edited.add(self.take_private(&rest, privacy, measure));
        edited
    }

    /// Applies one clipboard key.
    fn press(&mut self, key: &ClipboardKey, board: &mut Board<'_>) -> Edited {
        self.settle();
        let selected = !self.selection().is_empty();
        match key {
            ClipboardKey::Copy => {
                if selected {
                    board.copy(self.selected());
                }
                Edited::default()
            }
            ClipboardKey::Cut | ClipboardKey::CutOrDelete if selected => {
                if board.copy(self.selected()) {
                    self.apply(EditKey::plain(Edit::Delete))
                } else {
                    Edited::default()
                }
            }
            ClipboardKey::Cut => Edited::default(),
            ClipboardKey::CutOrDelete => self.apply(EditKey::plain(Edit::Delete)),
            ClipboardKey::Paste => match board.text() {
                Some(text) => self.paste(text),
                None => Edited::default(),
            },
            ClipboardKey::Pasted(text) => self.paste(text),
        }
    }

    /// Types `text` as a paste: what [`insert`](Self::insert) keeps of it,
    /// and no more than [`MAX_PASTE`] in a field with no limit of its own.
    fn paste(&mut self, text: &str) -> Edited {
        let end = match self.max_chars {
            Some(_) => None,
            None => text.char_indices().nth(MAX_PASTE).map(|(byte, _)| byte),
        };
        if end.is_some() {
            log::warn!(
                "pasted the first {MAX_PASTE} characters of a longer text; \
                 a text field's max_chars sets another limit"
            );
        }
        // Text committed ends any composition still shown, as typed text does.
        self.preedit = None;
        Edited {
            changed: self.insert(&text[..end.unwrap_or(text.len())]),
            submitted: false,
        }
    }
}

#[cfg(test)]
mod tests;
