//! A scene's tile: opened as the scene, or edited as a prefab.

use fanalor_assets::browse::Entry;
use fanalor_core::egui::{self, Ui};
use fanalor_core::UiFrame;

use crate::editor::Editor;
use crate::scene_dialogs::{self, Then};

/// The scene drawn alone in a side world of its own, one a frame, kept
/// on disk and drawn again only when it or a file it reads changes
/// ([`UiFrame::asset_thumbnail`]); until then a block with a word on it.
/// Either way the same drag as every loadable tile: dropped on the
/// viewport, a scene is spawned as a prefab.
///
/// The block's colour is its own rather than the sound's, so a folder
/// holding both reads at a glance. A file named as a prefab says PREFAB
/// instead, in the selection colour: the same format, meant for a
/// different gesture.
///
/// Double-clicked, a scene opens, through "save changes?" like every other
/// way to Open — Unity's and Godot's gesture — and a file named as a prefab
/// opens in prefab mode over the scene, as Unity's double-click on a prefab
/// does. The menu offers either for any scene, since any can be instanced,
/// and for a prefab "Create variant": a new prefab that follows it.
pub(super) fn tile(
    editor: &mut Editor,
    ui: &mut Ui,
    frame: &mut UiFrame<'_>,
    entry: &Entry,
    response: &egui::Response,
) {
    let prefab = crate::prefab::is_prefab_name(&entry.name);
    let (text, fill) = if prefab {
        ("PREFAB", ui.visuals().selection.bg_fill)
    } else {
        ("SCENE", ui.visuals().widgets.active.bg_fill)
    };
    super::thumbnail::tile(ui, frame, entry, response, text, fill);

    if super::double_clicked(editor, response) {
        if prefab {
            editor.prefab_mode.request_edit(entry.path.clone());
        } else {
            open(editor, frame, entry);
        }
    }
    response.context_menu(|ui| {
        if ui.button("Open as scene").clicked() {
            open(editor, frame, entry);
            ui.close();
        }
        if ui
            .button("Edit as prefab")
            .on_hover_text("on its own, over the open scene; Back returns to it")
            .clicked()
        {
            editor.prefab_mode.request_edit(entry.path.clone());
            ui.close();
        }
        if prefab
            && ui
                .button("Create variant")
                .on_hover_text(
                    "a new prefab following this one, but for what it is edited to override",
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

/// Opens the scene in place of the open one, through "save changes?".
fn open(editor: &mut Editor, frame: &mut UiFrame<'_>, entry: &Entry) {
    scene_dialogs::request(editor, frame, Then::Open(entry.path.clone()));
}
