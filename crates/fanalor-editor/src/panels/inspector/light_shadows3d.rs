//! A point or spot light's shadow: on or off, and its biases.

use fanalor_core::egui::{self, DragValue, Ui};
use fanalor_scene::LightShadows3D;

use super::active;
use super::point_light3d::problem;

/// Whether the light casts, and when it does its biases, in a grid named
/// `id`; what the shadow cannot be drawn with, under them.
pub(super) fn show(
    ui: &mut Ui,
    id: &str,
    shadows: &mut Option<LightShadows3D>,
) -> Option<&'static str> {
    let mut claim = None;
    let mut on = shadows.is_some();
    if ui
        .checkbox(&mut on, "casts shadows")
        .on_hover_text(
            "through the shadow map's sixteen tiles: a spot light takes one, a point light six; \
             the lights largest on screen get them, the rest light without a shadow",
        )
        .changed()
    {
        *shadows = on.then(LightShadows3D::default);
        claim = Some(if on {
            "Cast shadows"
        } else {
            "Stop casting shadows"
        });
    }
    let Some(shadows) = shadows else {
        return claim;
    };
    egui::Grid::new(id).num_columns(2).show(ui, |ui| {
        for (label, hint, value, gesture) in [
            (
                "bias",
                "texels a lit point is moved toward the light: more if lit surfaces speckle \
                 (acne), less if shadows float off what casts them",
                &mut shadows.bias,
                "Set shadow bias",
            ),
            (
                "normal bias",
                "texels a lit point is moved along its normal, more the more its surface slants: \
                 the cure for acne where the light grazes",
                &mut shadows.normal_bias,
                "Set shadow normal bias",
            ),
        ] {
            ui.label(label).on_hover_text(hint);
            let drag = DragValue::new(value).speed(0.01).range(0.0..=f32::MAX);
            claim = claim.or(active(&ui.add(drag), gesture));
            ui.end_row();
        }
    });
    problem(ui, shadows.problem());
    claim
}
