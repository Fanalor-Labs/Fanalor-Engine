//! The Create ▸ 3D list, drawn by the hierarchy's Create menu and by the
//! Scene menu from the one table, [`Item3D`].

use fanalor_core::egui::Ui;
use fanalor_core::UiFrame;

use crate::editor::Editor;
use crate::spawn;
use crate::spawn::items3d::Item3D;

/// The list, and the spawn it was asked for as one undo entry.
pub(crate) fn show(editor: &mut Editor, ui: &mut Ui, frame: &mut UiFrame<'_>) {
    if let Some(item) = buttons(ui) {
        spawn::record(editor, frame, item.undo_label(), |frame| {
            item.spawn(frame.world)
        });
        ui.close();
    }
}

/// One button per item, the meshes after a separator; the item clicked.
fn buttons(ui: &mut Ui) -> Option<Item3D> {
    let mut clicked = None;
    let mut meshes = false;
    for item in Item3D::all() {
        if item.is_mesh() && !meshes {
            ui.separator();
            meshes = true;
        }
        if ui
            .button(item.label())
            .on_hover_text(item.hover())
            .clicked()
        {
            clicked = Some(item);
        }
    }
    clicked
}

#[cfg(test)]
mod tests {
    use fanalor_core::egui::epaint::Shape;
    use fanalor_core::egui::Context;

    use super::*;

    /// Every text a pass painted.
    fn texts(shapes: &[Shape], out: &mut Vec<String>) {
        for shape in shapes {
            match shape {
                Shape::Text(text) => out.push(text.galley.text().to_owned()),
                Shape::Vec(inner) => texts(inner, out),
                _ => {}
            }
        }
    }

    #[test]
    fn the_list_draws_one_button_per_table_item() {
        let ctx = Context::default();
        let output = ctx.run_ui(Default::default(), |ui| {
            assert_eq!(buttons(ui), None, "nothing was clicked");
        });
        let shapes: Vec<Shape> = output.shapes.into_iter().map(|s| s.shape).collect();
        let mut drawn = Vec::new();
        texts(&shapes, &mut drawn);
        let table: Vec<&str> = Item3D::all().map(Item3D::label).collect();
        assert_eq!(table.len(), 12);
        assert_eq!(drawn, table);
    }
}
