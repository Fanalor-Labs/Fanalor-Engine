//! How large a [`Text`] is when it is drawn, for a game that lays out
//! around it: a chat's lines stacked by their height, a tag as wide as the
//! name in it.
//!
//! The draw's own layout ([`shape::layout_at`]), asked for before the draw
//! and kept by the cache the draw reads: not a second one that could
//! disagree with it.

use std::borrow::Cow;

use fanalor_assets::{Atlases, Fonts, Textures};
use fanalor_render::glam::Vec2;

use super::icons::IconShapes;
use super::{paragraph, shape, ui_px, Text};
use crate::Locale;

#[cfg(test)]
mod tests;

/// How large a text is when drawn.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
#[non_exhaustive]
pub struct TextSize {
    /// Its box, in the points a [`UiRect`](crate::UiRect) is given in: as
    /// wide as its widest line, as tall as from the first line's ascent to
    /// the last line's descent. A rect of this size at the same place shows
    /// the same lines — unless the width asked for is narrower than a
    /// letter: keep that width there. A wrapped line may pass the width
    /// asked for by up to a 1024th of the text's size, which no eye sees.
    pub size: Vec2,
    /// How many lines it is drawn on: one for each `\n` and each wrap, and
    /// one more. An empty text is one empty line, as tall as its font; no
    /// line at all — and no size — is a text with no font to draw it in.
    pub lines: usize,
}

/// `text` as it is, laid out at `px` raster pixels an em and wrapped at
/// `width` entity units.
fn measure_at(text: &Text, fonts: &Fonts, px: u32, width: Option<f32>) -> TextSize {
    let Some(layout) = shape::layout_at(text, fonts, px, width) else {
        return TextSize::default();
    };
    let bounds = shape::bounds_of(text, &layout, px);
    let size = bounds.max - bounds.min;
    TextSize {
        // A text of no size, or of one that is no number, covers nothing.
        size: if size.is_finite() {
            size.max(Vec2::ZERO)
        } else {
            Vec2::ZERO
        },
        lines: layout.line_widths.len(),
    }
}

/// Measures texts as the draw will lay them out: the stores it resolves
/// them with, borrowed for as long as a game asks. Reads faces and images'
/// sizes, never a device, so it answers in a run without one.
pub struct TextMeasure<'a> {
    fonts: &'a mut Fonts,
    atlases: Option<&'a mut Atlases>,
    textures: Option<&'a Textures>,
    icons: &'a mut IconShapes,
}

impl<'a> TextMeasure<'a> {
    /// Over `fonts`, and for `[icon=…]` tags `atlases`, the images already
    /// in `textures` — `None` with no device — and `icons` for the rest.
    pub fn new(
        fonts: &'a mut Fonts,
        atlases: Option<&'a mut Atlases>,
        textures: Option<&'a Textures>,
        icons: &'a mut IconShapes,
    ) -> Self {
        Self {
            fonts,
            atlases,
            textures,
            icons,
        }
    }

    /// How large `text` is drawn in a [`UiRect`](crate::UiRect) `width`
    /// points wide — of any width, with `None` — at `scale` physical pixels
    /// a point.
    ///
    /// Resolved as the frame resolves it before drawing: a keyed text says
    /// `locale`'s string, in the faces `locale` falls back to; a face it
    /// names is loaded the first time, one that will not load is the
    /// default's; an icon has its picture's shape. Asking again costs what
    /// drawing it again does, a lookup in the layouts kept.
    pub fn measure(
        &mut self,
        text: &Text,
        locale: &Locale,
        scale: f32,
        width: Option<f32>,
    ) -> TextSize {
        let mut text = Cow::Borrowed(text);
        if let Some(key) = &text.key {
            let string = locale.text(key);
            if text.content != string {
                let string = string.to_owned();
                text.to_mut().content = string;
            }
        }
        locale.apply_fonts(self.fonts);
        if text.font_handle.is_none() {
            let path = text.font.clone();
            text.to_mut().set_font(path, self.fonts);
        }
        paragraph::load_fonts(&text, self.fonts);
        let icons = self.icons.of(
            &text,
            self.atlases.as_deref_mut(),
            self.textures,
            self.fonts.root(),
        );
        if let Some(icons) = icons {
            text.to_mut().icons = icons;
        }
        let wrap = match width {
            Some(width) => text.wrap_in(width),
            None => text.max_width,
        };
        measure_at(&text, self.fonts, ui_px(&text, scale), wrap)
    }
}
