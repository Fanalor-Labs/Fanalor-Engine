//! The hierarchy's Create menu: 3D entities — an empty, a camera, the
//! lights, the environment, a sprite, the built-in meshes.
//!
//! Godot's "Add Node" offers `Node3D` and Unity's hierarchy "Create Empty";
//! this is that, filed under the dimension it is placed in. The list is the
//! one the Scene menu draws too ([`crate::panels::create3d`]).

use fanalor_core::egui::Ui;
use fanalor_core::UiFrame;

use crate::editor::Editor;
use crate::panels::create3d;

/// The menu, and the spawn it was asked for as one undo entry.
pub(super) fn show(editor: &mut Editor, ui: &mut Ui, frame: &mut UiFrame<'_>) {
    let picked = ui
        .menu_button("Create", |ui| {
            ui.menu_button("3D", create3d::buttons).inner.flatten()
        })
        .inner
        .flatten();
    if let Some(item) = picked {
        create3d::record(editor, frame, item);
    }
}
