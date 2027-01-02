//! What a particle of either dimension is over its life: its size and size
//! curve, speed curve, colours or gradient, alpha curve, and spin.

use fanalor_core::egui::{self, DragValue, Ui};
use fanalor_scene::{Curve, Gradient};

use super::super::active;
use super::super::curve_edit;
use super::super::gradient_edit;
use super::drag;

/// The fields an emitter has in both dimensions, under the same names.
pub(in super::super) struct OverLife<'a> {
    pub size: &'a mut (f32, f32),
    pub size_curve: &'a mut Option<Curve>,
    pub speed_curve: &'a mut Option<Curve>,
    pub color_start: &'a mut [f32; 4],
    pub color_end: &'a mut [f32; 4],
    pub gradient: &'a mut Option<Gradient>,
    pub alpha_curve: &'a mut Option<Curve>,
    pub rotation: &'a mut (f32, f32),
    pub angular_velocity: &'a mut (f32, f32),
}

pub(in super::super) fn show(ui: &mut Ui, life: OverLife<'_>) -> Option<&'static str> {
    let mut claim = None;
    egui::Grid::new("particle_size")
        .num_columns(3)
        .show(ui, |ui| {
            ui.label("size start / end");
            claim = claim.or(drag(ui, &mut life.size.0, 0.01, 0.0..=100.0));
            claim = claim.or(drag(ui, &mut life.size.1, 0.01, 0.0..=100.0));
            ui.end_row();
        });
    claim = claim.or(curve_edit::optional(
        ui,
        "size over life",
        "multiplies the size, birth to death",
        life.size_curve,
        2.0,
    ));
    claim = claim.or(curve_edit::optional(
        ui,
        "speed over life",
        "multiplies how far a particle goes: 0 holds it still",
        life.speed_curve,
        2.0,
    ));

    let mut graded = life.gradient.is_some();
    if ui
        .checkbox(&mut graded, "colour gradient")
        .on_hover_text("in place of the start and end colours")
        .changed()
    {
        *life.gradient = graded.then(|| Gradient::linear(*life.color_start, *life.color_end));
        claim = claim.or(Some("Edit gradient"));
    }
    match life.gradient {
        Some(gradient) => {
            claim = claim.or(gradient_edit::show(ui, "particle_gradient", gradient));
        }
        None => {
            ui.horizontal(|ui| {
                ui.label("colour start / end");
                for colour in [life.color_start, life.color_end] {
                    let popup = ui.auto_id_with("popup");
                    let response = crate::panels::colour_edit::rgba(ui, colour);
                    if egui::Popup::is_id_open(ui.ctx(), popup) || response.changed() {
                        claim = claim.or(Some("Edit particles"));
                    }
                }
            });
        }
    }
    claim = claim.or(curve_edit::optional(
        ui,
        "alpha over life",
        "multiplies the colour's alpha",
        life.alpha_curve,
        1.0,
    ));

    egui::Grid::new("particle_spin")
        .num_columns(3)
        .show(ui, |ui| {
            ui.label("rotation °");
            claim = claim.or(degree_range(ui, life.rotation));
            ui.end_row();
            ui.label("spin ° / s");
            claim = claim.or(degree_range(ui, life.angular_velocity));
            ui.end_row();
        });
    claim
}

/// A range of angles kept in radians, dragged in degrees.
fn degree_range(ui: &mut Ui, range: &mut (f32, f32)) -> Option<&'static str> {
    let mut claim = None;
    for end in [&mut range.0, &mut range.1] {
        let mut degrees = end.to_degrees();
        let response = ui.add(DragValue::new(&mut degrees).speed(1.0));
        if let Some(label) = active(&response, "Edit particles") {
            *end = degrees.to_radians();
            claim = Some(label);
        }
    }
    claim
}
