//! The Create ▸ 3D list, drawn by the hierarchy's Create menu and by the
//! Scene menu from the one table, [`Item3D`].

use fanalor_core::egui::Ui;
use fanalor_core::UiFrame;

use crate::editor::Editor;
use crate::spawn;
use crate::spawn::items3d::Item3D;

/// What the submenu of the particle presets is called.
pub(crate) const PARTICLES: &str = "Particles";

/// Spawns `item`, as one undo entry.
pub(crate) fn record(editor: &mut Editor, frame: &mut UiFrame<'_>, item: Item3D) {
    spawn::record(editor, frame, item.undo_label(), |frame| {
        item.spawn(frame.world)
    });
}

/// One button per item, the particle presets in a submenu and the meshes
/// after a separator; the item clicked, which closes the menu the list is
/// in.
pub(crate) fn buttons(ui: &mut Ui) -> Option<Item3D> {
    let mut clicked = None;
    let mut meshes = false;
    for item in Item3D::all().filter(|item| !item.is_particles()) {
        if item.is_mesh() && !meshes {
            clicked = clicked.or(particles(ui));
            ui.separator();
            meshes = true;
        }
        clicked = clicked.or(button(ui, item));
    }
    clicked
}

/// The particle presets, a submenu.
fn particles(ui: &mut Ui) -> Option<Item3D> {
    ui.menu_button(PARTICLES, |ui| {
        Item3D::all()
            .filter(|item| item.is_particles())
            .fold(None, |clicked, item| clicked.or(button(ui, item)))
    })
    .inner
    .flatten()
}

/// `item`'s button; `item` when it is clicked.
fn button(ui: &mut Ui, item: Item3D) -> Option<Item3D> {
    let clicked = ui
        .button(item.label())
        .on_hover_text(item.hover())
        .clicked();
    clicked.then(|| {
        ui.close();
        item
    })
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
        let mut table: Vec<&str> = Item3D::all()
            .filter(|item| !item.is_particles())
            .map(Item3D::label)
            .collect();
        assert_eq!(table.len(), 13);
        // The presets are behind their submenu's button, before the meshes.
        table.insert(8, PARTICLES);
        let drawn: Vec<&str> = drawn
            .iter()
            .map(|text| text.trim_matches(['⏵', ' ']))
            .collect();
        let drawn: Vec<&str> = drawn.into_iter().filter(|text| !text.is_empty()).collect();
        assert_eq!(drawn, table);
    }
}
