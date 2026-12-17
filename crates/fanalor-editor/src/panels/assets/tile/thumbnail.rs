//! A tile showing its asset's thumbnail: drawn by the engine for its kind
//! and kept on disk (stage 183), a badge until it arrives or when the
//! asset has none.

use fanalor_assets::browse::Entry;
use fanalor_core::egui::{self, Color32, Rect, Ui};
use fanalor_core::UiFrame;

use super::{badge_tile, drag_source, paint_block, picture};

/// The thumbnail of `entry` ([`UiFrame::asset_thumbnail`]) — asked for
/// only while the tile is on screen, so a long folder scrolled past
/// draws nothing — or, until it is drawn or where it cannot be, a block
/// of `fill` saying `text`. Armed as a drag either way.
pub(super) fn tile(
    ui: &mut Ui,
    frame: &mut UiFrame<'_>,
    entry: &Entry,
    response: &egui::Response,
    text: &str,
    fill: Color32,
) {
    let thumbnail = ui
        .is_rect_visible(response.rect)
        .then(|| frame.asset_thumbnail(&entry.path))
        .flatten();
    let Some(id) = thumbnail else {
        badge_tile(ui, entry, response, text, fill);
        return;
    };
    paint_block(ui, response.rect, ui.visuals().extreme_bg_color);
    ui.painter().image(
        id,
        picture(response.rect),
        Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
        Color32::WHITE,
    );
    drag_source(ui, entry, response);
}
