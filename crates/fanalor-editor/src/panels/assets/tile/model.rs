//! A glTF model's tile: the model drawn whole, Instantiate, and a variant
//! to add components to.

use fanalor_assets::browse::Entry;
use fanalor_core::egui::{self, Ui};
use fanalor_core::UiFrame;

use crate::editor::Editor;

/// The model lit and framed whole, drawn offscreen once — through a side
/// world of its own, kept on disk — and again only when the model or a
/// file it reads changes ([`UiFrame::asset_thumbnail`]); a badge until
/// then.
///
/// Double-clicked, or Instantiate in its menu, it is placed at the world
/// origin as a prefab instance of the file, one undo entry; dragged into
/// the 3D view, it lands on the surface under the pointer
/// (`view3d/drop.rs`). "Create variant" writes `<name> Variant.prefab.ron`
/// beside it: a prefab whose root is the model's instance, following its
/// re-imports, where colliders, `Pickable`, a ragdoll or IK are added in
/// prefab mode — the model itself is its exporter's.
pub(super) fn tile(
    editor: &mut Editor,
    ui: &mut Ui,
    frame: &mut UiFrame<'_>,
    entry: &Entry,
    response: &egui::Response,
) {
    let fill = ui.visuals().widgets.active.bg_fill;
    // Into the 3D view, as a prefab drops; the 2D view refuses it.
    super::thumbnail::tile(ui, frame, entry, response, "3D", fill);
    if super::double_clicked(editor, response) {
        instantiate(editor, frame, entry);
    }
    response.context_menu(|ui| {
        if ui
            .button("Instantiate")
            .on_hover_text("an instance of the model at the origin, following its file")
            .clicked()
        {
            instantiate(editor, frame, entry);
            ui.close();
        }
        if ui
            .button("Create variant")
            .on_hover_text(
                "a prefab beside it whose root is the model: add components there, \
                 and it follows every re-import",
            )
            .clicked()
        {
            if let Err(e) = crate::prefab::create_variant(editor, frame, &entry.path) {
                log::error!("{e}");
            }
            ui.close();
        }
    });
}

/// Places an instance of the model at the origin, selected, as one entry.
fn instantiate(editor: &mut Editor, frame: &mut UiFrame<'_>, entry: &Entry) {
    let path = entry.path.clone();
    crate::spawn::record_all(editor, frame, "Instantiate model", |frame, registry| {
        crate::spawn::model(
            frame,
            registry,
            fanalor_scene::Transform3D::default(),
            &path,
        )
    });
}
