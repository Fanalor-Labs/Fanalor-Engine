//! The mark of a text field that shows signs instead of its letters.

use std::borrow::Cow;

use fanalor_assets::{Font, Fonts};
use fanalor_ecs::{Entity, World};

use crate::text::Text;

/// What a hidden letter is drawn as when nothing says otherwise.
const SIGN: char = '•';

/// Tried in turn when no font of the text has the mark's own sign.
const OTHERS: [char; 3] = [SIGN, '*', '-'];

/// Hides what this entity's [`UiTextField`](super::UiTextField) holds, for a
/// password: the field shows one [`sign`](Self::sign) for each character,
/// what an input method is composing included, and its placeholder as it is.
///
/// Godot's `LineEdit.secret`. The caret, the selection, the pointer and the
/// scrolling go by the signs, so nothing on screen depends on the letters
/// but how many they are; a word at a time (Ctrl and an arrow) goes to the
/// end of the text, for its spaces would be told by where the caret stops.
/// Nothing is copied or cut from it; a paste works.
///
/// It may be put and taken off as the game runs, for a button that shows
/// the password. The field's copies are then as any other's, unless
/// [`UiSecretCopy`](super::UiSecretCopy) is beside it.
///
/// Beside anything but a text field it does nothing.
///
/// It hides what is on the screen. The field's `text` is the game's to read
/// all the same, and is saved in a scene file as it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[non_exhaustive]
pub struct UiHiddenText {
    /// Drawn for each character. One that no font of the text has, or that
    /// is no sign at all (a control or an invisible character), is drawn as `•`, `*` or
    /// `-`, the first of them there is.
    #[serde(default = "sign", skip_serializing_if = "is_default")]
    pub sign: char,
}

fn sign() -> char {
    SIGN
}

fn is_default(sign: &char) -> bool {
    *sign == SIGN
}

impl Default for UiHiddenText {
    fn default() -> Self {
        Self::with_sign(SIGN)
    }
}

impl UiHiddenText {
    /// The registered name a scene file stores it under.
    pub const NAME: &'static str = "UiHiddenText";

    /// A mark drawing `sign` for each character.
    pub fn with_sign(sign: char) -> Self {
        Self { sign }
    }

    /// The sign as `style` can draw it: this one, or the first other its
    /// fonts have. A space where they have none, never a missing glyph's
    /// box; and never the letters.
    fn drawable(self, style: Option<&Text>, fonts: Option<&Fonts>) -> char {
        let wanted =
            (super::edit::kept(&self.sign) && !is_invisible(self.sign)).then_some(self.sign);
        let mut signs = wanted.into_iter().chain(OTHERS);
        let (Some(fonts), Some(font)) = (fonts, style.and_then(|text| text.font_handle)) else {
            // Nothing to draw with: one sign counts as well as another.
            return signs.next().unwrap_or(SIGN);
        };
        let chain = fonts.chain(font);
        signs
            .find(|sign| {
                chain
                    .iter()
                    .filter_map(|font| fonts.try_get(*font).and_then(Font::face))
                    .any(|face| face.has_glyph(*sign))
            })
            .unwrap_or(' ')
    }
}

/// Whether `sign` is one that fonts have and draw nothing for, with no width
/// either (Unicode's `Default_Ignorable_Code_Point`): a field of them would
/// look empty, its caret still.
fn is_invisible(sign: char) -> bool {
    matches!(
        sign,
        '\u{ad}'
            | '\u{34f}'
            | '\u{61c}'
            | '\u{115f}'..='\u{1160}'
            | '\u{17b4}'..='\u{17b5}'
            | '\u{180b}'..='\u{180f}'
            | '\u{200b}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{206f}'
            | '\u{3164}'
            | '\u{fe00}'..='\u{fe0f}'
            | '\u{feff}'
            | '\u{ffa0}'
            | '\u{fff0}'..='\u{fff8}'
            | '\u{1bca0}'..='\u{1bca3}'
            | '\u{1d173}'..='\u{1d17a}'
            | '\u{e0000}'..='\u{e0fff}'
    )
}

/// The sign `entity`'s field draws for each character, in `style`; `None`
/// for a field that shows its text.
pub(crate) fn sign_of(
    world: &World,
    entity: Entity,
    style: Option<&Text>,
    fonts: Option<&Fonts>,
) -> Option<char> {
    let hidden = world.get::<UiHiddenText>(entity)?;
    Some(hidden.drawable(style, fonts))
}

/// `text` as it is drawn: itself, or a `sign` for each of its characters —
/// what a caret steps over, so its places are the same in both.
pub(crate) fn masked(text: &str, sign: Option<char>) -> Cow<'_, str> {
    match sign {
        Some(sign) => text.chars().map(|_| sign).collect::<String>().into(),
        None => text.into(),
    }
}

#[cfg(test)]
mod tests;
