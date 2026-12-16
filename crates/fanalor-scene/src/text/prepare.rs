//! Text made ready for a frame: fonts resolved, glyphs rasterized at the
//! size each text draws at.

use fanalor_assets::Fonts;
use fanalor_ecs::World;

use super::{paragraph, shape, Text};
use crate::ui::UiRect;

/// Re-resolves every [`Text`]'s font handle from its path.
pub fn resolve_fonts(world: &mut World, fonts: &mut Fonts) {
    for (_, text) in world.query_mut::<Text>() {
        let path = text.font.clone();
        text.set_font(path, fonts);
    }
}

/// Rasterizes every glyph the world's texts will draw this frame.
///
/// Before the batch, never during it: the atlas may grow and repack as
/// glyphs are added, and a UV taken before the last insertion would point at
/// where a glyph used to be. A screen-space text is rasterized at its
/// on-screen size, [`ui_px`] at `ui_scale` physical pixels per point.
pub fn prepare(world: &World, fonts: &mut Fonts, ui_scale: f32) {
    for (entity, text) in world.query::<Text>() {
        let px = if world.get::<UiRect>(entity).is_some() {
            ui_px(text, ui_scale)
        } else {
            text.px()
        };
        // A field draws what was typed, brackets and all.
        let plain;
        let text = if text.rich && world.get::<crate::UiTextField>(entity).is_some() {
            plain = Text {
                rich: false,
                ..text.clone()
            };
            &plain
        } else {
            text
        };
        paragraph::load_fonts(text, fonts);
        if let Some(layout) = shape::wrapped(text, fonts, px) {
            fonts.rasterize(&layout);
        }
    }
    // What the UI draws over its elements: open lists, shown tooltips.
    for text in crate::ui::overlay::texts(world, fonts) {
        paragraph::load_fonts(&text, fonts);
        if let Some(layout) = shape::wrapped(&text, fonts, ui_px(&text, ui_scale)) {
            fonts.rasterize(&layout);
        }
    }
}

/// The raster size of a text drawn in a [`UiRect`]: its `size` in points at
/// `scale` physical pixels per point, so each glyph texel is one pixel on
/// screen and stays crisp. `pixels_per_em` is a world-space concern and is
/// ignored here.
pub fn ui_px(text: &Text, scale: f32) -> u32 {
    let px = (text.size * scale).round();
    if px.is_finite() && px >= 1.0 {
        (px as u32).min(Text::MAX_PIXELS_PER_EM)
    } else {
        1
    }
}
