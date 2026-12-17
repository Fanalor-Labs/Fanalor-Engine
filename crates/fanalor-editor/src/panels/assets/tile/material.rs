//! A material's tile: a surface material on a lit sphere, a sprite
//! material on a quad.

use fanalor_assets::browse::Entry;
use fanalor_core::egui::{self, Ui};
use fanalor_core::UiFrame;

/// The material drawn on its shape through a side world of its own, kept
/// on disk and drawn again only when the file or an image or shader it
/// names changes ([`UiFrame::asset_thumbnail`]); a badge until then or
/// for one that cannot be read. Either drags its path onto a mesh's or a
/// sprite's material field.
pub(super) fn tile(ui: &mut Ui, frame: &mut UiFrame<'_>, entry: &Entry, response: &egui::Response) {
    let fill = ui.visuals().widgets.hovered.bg_fill;
    super::thumbnail::tile(ui, frame, entry, response, "MAT", fill);
}
