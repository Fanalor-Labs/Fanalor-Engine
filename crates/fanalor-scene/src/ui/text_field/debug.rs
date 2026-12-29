//! What typed text shows in a log: how long it is, never what it says.
//!
//! In every field, not only a hidden one: the mark is another component,
//! which a field's own `Debug` cannot see, and the typing is on its way to
//! a field it does not know.

use std::fmt::{Debug, Formatter, Result};

use super::{Preedit, TextInput, UiTextField};

/// Never the text, which may be a password: how long it is.
impl Debug for UiTextField {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        f.debug_struct(UiTextField::NAME)
            .field("text", &format_args!("{} bytes", self.text.len()))
            .field("placeholder", &self.placeholder)
            .field("max_chars", &self.max_chars)
            .field("selection_color", &self.selection_color)
            .field("caret", &self.caret)
            .field("anchor", &self.anchor)
            .field("preedit", &self.preedit)
            .field("scroll", &self.scroll)
            .field("focused", &self.focused)
            .finish()
    }
}

/// Never the text, which may be a password: how long it is.
impl Debug for Preedit {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        f.debug_struct("Preedit")
            .field("text", &format_args!("{} bytes", self.text.len()))
            .field("cursor", &self.cursor)
            .finish()
    }
}

/// Never what was typed, which may be a password: how long it is.
impl Debug for TextInput {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        f.debug_struct("TextInput")
            .field("typed", &format_args!("{} bytes", self.typed.len()))
            .field("keys", &self.keys)
            .field("preedit", &self.preedit)
            .finish()
    }
}
