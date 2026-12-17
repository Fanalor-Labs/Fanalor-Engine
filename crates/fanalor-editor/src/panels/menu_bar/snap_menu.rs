//! The Edit menu's grid and snapping.

use fanalor_core::egui;

/// Snapping on or off, the grid shown or not, and the three steps.
pub(super) fn show(ui: &mut egui::Ui, snap: &mut crate::snap::Snap) {
    ui.checkbox(&mut snap.enabled, "Snap to grid")
        .on_hover_text("moves land on the grid, turns and scales on steps; Ctrl flips it");
    ui.checkbox(&mut snap.show_grid, "Show grid");
    ui.checkbox(&mut snap.align, "Align to normal")
        .on_hover_text(
            "a surface snap (Ctrl+Shift while dragging the move gizmo's centre in 3D) \
         stands what it places up along the surface",
        );
    egui::Grid::new("snap_steps").num_columns(2).show(ui, |ui| {
        ui.label("grid");
        ui.add(
            egui::DragValue::new(&mut snap.step)
                .speed(0.01)
                .range(0.01..=1000.0),
        );
        ui.end_row();
        ui.label("angle");
        ui.add(
            egui::DragValue::new(&mut snap.angle)
                .speed(0.5)
                .range(0.1..=180.0)
                .suffix("°"),
        );
        ui.end_row();
        ui.label("scale");
        ui.add(
            egui::DragValue::new(&mut snap.scale)
                .speed(0.01)
                .range(0.01..=100.0),
        );
        ui.end_row();
    });
}
