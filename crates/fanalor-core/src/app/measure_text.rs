//! How large a text is drawn, asked from a tick: `tick.measure_text`.
//!
//! The tick is lent the stores the draw resolves a text with — faces,
//! slicings — and loads into them what a text names, as the draw would a
//! moment later. Taken out of the app for the turn rather than borrowed, so
//! that a game can measure through a shared [`Tick`] while it reads the
//! text from [`Tick::world`]. See
//! docs/decisions/d168-a-game-measures-a-text-with-the-layout-that-draws-it.md.

use std::cell::RefCell;

use fanalor_assets::{Atlases, Fonts, Textures};
use fanalor_scene::text::icons::IconShapes;
use fanalor_scene::text::TextMeasure;
use fanalor_scene::{Text, TextSize};

use super::tick::Tick;
use super::App;

/// The app's stores a text is measured with, for one turn.
#[derive(Default)]
pub(super) struct TextStores {
    fonts: Option<Fonts>,
    atlases: Option<Atlases>,
    icons: IconShapes,
}

/// What a tick measures with.
pub(super) struct Measuring<'a> {
    /// Shared, not `&'a mut` in the cell: a [`Tick`] stays covariant.
    pub(super) stores: &'a RefCell<TextStores>,
    /// The images already loaded; `None` with no device.
    pub(super) textures: Option<&'a Textures>,
    /// Physical pixels a UI point, this frame.
    pub(super) scale: f32,
}

impl App {
    /// Takes the stores out for a turn;
    /// [`put_back_text_stores`](Self::put_back_text_stores) after it.
    pub(super) fn take_text_stores(&mut self) -> RefCell<TextStores> {
        RefCell::new(TextStores {
            fonts: self.fonts.take(),
            atlases: self.atlases.take(),
            icons: std::mem::take(&mut self.icon_shapes),
        })
    }

    pub(super) fn put_back_text_stores(&mut self, stores: RefCell<TextStores>) {
        let stores = stores.into_inner();
        self.fonts = stores.fonts;
        self.atlases = stores.atlases;
        self.icon_shapes = stores.icons;
    }
}

impl Tick<'_> {
    /// How large `text` is drawn in a [`UiRect`](fanalor_scene::UiRect)
    /// `width` points wide, or of any width with `None`: its size in those
    /// points, and how many lines it takes. For what is laid out around
    /// words of any length — a chat's lines one over the other, a tag as
    /// wide as the name in it.
    ///
    /// ```no_run
    /// # fn stack(tick: &mut fanalor_core::Tick<'_>, line: fanalor_ecs::Entity) {
    /// use fanalor_scene::{Text, UiRect};
    ///
    /// // Each chat line as tall as the rows it breaks into at 240 points.
    /// let tall = match tick.world.get::<Text>(line) {
    ///     Some(text) => tick.measure_text(text, Some(240.0)).size.y,
    ///     None => 0.0,
    /// };
    /// if let Some(rect) = tick.world.get_mut::<UiRect>(line) {
    ///     rect.offset_max.y = rect.offset_min.y + tall;
    /// }
    /// # }
    /// ```
    ///
    /// The draw's own layout, not an estimate: the same shaping, fallback
    /// faces, wraps, line spacing and inline tags, at this frame's scale. A
    /// rect of the size it answers shows the same lines, whatever the HUD
    /// size (`tick.ui.set_scale`) and the display's scale make of a point.
    /// Its width may pass `width` by up to a 1024th of the text's size: a
    /// line that close still fits. In a rect narrower than a letter, keep
    /// the width you asked with; one of the measured width may break
    /// elsewhere.
    ///
    /// - **Wrapping is the text's**: one with a
    ///   [`max_width`](Text::max_width) wraps at the narrower of it and
    ///   `width`, as in a rect; one with none is as wide as it is, whatever
    ///   `width` is.
    /// - **A [`key`](Text::key)** is measured as the string the current
    ///   language has for it — the one just switched to, if this tick did;
    ///   the frame draws it in that language, whichever hook this is.
    /// - **A font** nothing has loaded yet is loaded now, as the draw would
    ///   load it; one that will not load is measured, and drawn, in the
    ///   default font. With no font at all nothing is drawn: no size, no
    ///   lines.
    /// - **An empty text** is one empty line, as tall as its font.
    /// - **With no window** ([`Headless`](crate::Headless), a dedicated
    ///   server) it answers the same: a layout reads the font's file, not a
    ///   device.
    ///
    /// Cheap to ask every frame for a hundred lines: a layout is kept, and
    /// drawing the text at the width it was measured at finds it. A plain
    /// text's size is the same at every scale; in a rich one, a `[size]`
    /// or a `[b]` with no bold face is rounded to the pixel, so measure it
    /// again when the scale changes rather than keep the answer. A text on
    /// a [`UiPanel3D`](fanalor_scene::UiPanel3D) is measured the same, in
    /// the panel's points, with that same rounding between the screen's
    /// scale and the panel's. A plain text in the world — no rect — is
    /// measured in its entity's units; a rich one there is near, not exact,
    /// as it is drawn at its own [`pixels_per_em`](Text::pixels_per_em).
    pub fn measure_text(&self, text: &Text, width: Option<f32>) -> TextSize {
        // Never borrowed while a caller holds it: nothing below calls out.
        let stores = &mut *self.measuring.stores.borrow_mut();
        let Some(fonts) = stores.fonts.as_mut() else {
            return TextSize::default();
        };
        TextMeasure::new(
            fonts,
            stores.atlases.as_mut(),
            self.measuring.textures,
            &mut stores.icons,
        )
        .measure(text, self.locale, self.measuring.scale, width)
    }
}
