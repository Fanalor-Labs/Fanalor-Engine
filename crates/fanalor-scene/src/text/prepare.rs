//! Text made ready for a frame: fonts resolved, glyphs rasterized at the
//! size each text draws at.

use fanalor_assets::Fonts;
use fanalor_ecs::{Entity, World};

use super::{paragraph, shape, Text};
use crate::ui::UiRect;

#[cfg(test)]
mod tests;

/// Re-resolves every [`Text`]'s font handle from its path.
pub fn resolve_fonts(world: &mut World, fonts: &mut Fonts) {
    for (_, text) in world.query_mut::<Text>() {
        let path = text.font.clone();
        text.set_font(path, fonts);
    }
}

/// Rasterizes every glyph the world's texts will draw this frame, but those
/// on a [`UiPanel3D`](crate::UiPanel3D) ([`prepare_panels`]).
///
/// Before the batch, never during it: the atlas may grow and repack as
/// glyphs are added, and a UV taken before the last insertion would point at
/// where a glyph used to be. A screen-space text is rasterized at its
/// on-screen size, [`ui_px`] at `ui_scale` physical pixels per point.
pub fn prepare(world: &World, fonts: &mut Fonts, ui_scale: f32) {
    let panels = crate::ui::root::has_panels(world);
    for (entity, text) in world.query::<Text>() {
        let px = if world.get::<UiRect>(entity).is_some() {
            if panels && !crate::ui::root::on_screen(world, entity) {
                continue;
            }
            ui_px(text, ui_scale)
        } else {
            text.px()
        };
        rasterize(world, entity, text, fonts, px);
    }
    // What the UI draws over its elements: open lists, shown tooltips.
    for (entity, text) in crate::ui::overlay::texts(world, fonts) {
        if panels && !crate::ui::root::on_screen(world, entity) {
            continue;
        }
        paragraph::load_fonts(&text, fonts);
        if let Some(layout) = shape::wrapped(&text, fonts, ui_px(&text, ui_scale)) {
            fonts.rasterize(&layout);
        }
    }
}

/// Rasterizes the glyphs of every text on a [`UiPanel3D`](crate::UiPanel3D)
/// — its elements' and their overlays' (open lists, shown tooltips) — at
/// its panel's pixels a point ([`PanelPicture::scale`]): what [`prepare`]
/// leaves out. A panel that draws nothing has nothing raster.
///
/// [`PanelPicture::scale`]: crate::ui::PanelPicture::scale
pub fn prepare_panels(world: &World, fonts: &mut Fonts) {
    if !crate::ui::root::has_panels(world) {
        return;
    }
    for (entity, text) in world.query::<Text>() {
        if world.get::<UiRect>(entity).is_none() {
            continue;
        }
        let Some(scale) = panel_scale(world, entity) else {
            continue;
        };
        rasterize(world, entity, text, fonts, ui_px(text, scale));
    }
    for (entity, text) in crate::ui::overlay::texts(world, fonts) {
        let Some(scale) = panel_scale(world, entity) else {
            continue;
        };
        paragraph::load_fonts(&text, fonts);
        if let Some(layout) = shape::wrapped(&text, fonts, ui_px(&text, scale)) {
            fonts.rasterize(&layout);
        }
    }
}

/// The pixels a point of the panel `entity`'s UI is drawn on; `None` on
/// the screen, or on a panel that draws nothing.
fn panel_scale(world: &World, entity: Entity) -> Option<f32> {
    let crate::UiRoot::Panel(panel) = crate::ui::root::root_of(world, entity) else {
        return None;
    };
    let picture = world.get::<crate::UiPanel3D>(panel)?.picture()?;
    Some(picture.scale)
}

/// Rasterizes `entity`'s `text` at `px` pixels an em: a field's as typed,
/// brackets and all.
fn rasterize(world: &World, entity: Entity, text: &Text, fonts: &mut Fonts, px: u32) {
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
