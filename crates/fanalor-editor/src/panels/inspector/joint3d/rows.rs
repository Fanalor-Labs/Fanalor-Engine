//! The 3D joint section's own rows: an axis, the reference rotation and
//! a ball's cone — the rest are the 2D section's.

use fanalor_core::egui::{DragValue, RichText, Ui};
use fanalor_render::glam::{Quat, Vec3};
use fanalor_scene::Transform3D;

use super::super::active;

/// A row for a direction stored as a vector, edited as its three parts
/// and kept unit length — an edit that would leave it of no length is
/// refused, so the inspector can never make a zero one.
pub(in crate::panels::inspector) fn axis(
    ui: &mut Ui,
    label: &str,
    hint: &str,
    axis: &mut Vec3,
) -> Option<&'static str> {
    ui.label(label).on_hover_text(hint);
    let mut claim = None;
    ui.horizontal(|ui| {
        let mut shown = *axis;
        for value in [&mut shown.x, &mut shown.y, &mut shown.z] {
            let response = ui.add(DragValue::new(value).speed(0.01).range(-1.0..=1.0));
            claim = claim.or(active(&response, "Edit joint"));
        }
        if shown != *axis {
            *axis = unit_or(shown, *axis);
        }
    });
    ui.end_row();
    claim
}

/// `edited` made unit length, or `before` when it has none to make.
pub(in crate::panels::inspector) fn unit_or(edited: Vec3, before: Vec3) -> Vec3 {
    edited.try_normalize().unwrap_or(before)
}

/// A row for the reference rotation, shown as Euler angles in degrees in
/// the transform's YXZ order.
pub(in crate::panels::inspector) fn reference(
    ui: &mut Ui,
    reference: &mut Quat,
) -> Option<&'static str> {
    ui.label("reference").on_hover_text(
        "a's rotation in b's frame at which the joint stands at zero: what angles, limits and held turns are measured from",
    );
    let mut claim = None;
    ui.horizontal(|ui| {
        let before = Transform3D {
            rotation: *reference,
            ..Default::default()
        }
        .euler_degrees();
        let mut shown = before;
        for value in [&mut shown.x, &mut shown.y, &mut shown.z] {
            let response = ui.add(DragValue::new(value).speed(0.5).suffix("°"));
            claim = claim.or(active(&response, "Edit joint"));
        }
        if shown != before {
            *reference = Transform3D::from_euler_degrees(shown).rotation;
        }
    });
    ui.end_row();
    claim
}

/// A row for a ball's cone, which may be off: a box, and its half-angle in
/// degrees when on. Switched on, it starts at `start` radians — not at
/// zero, which would hold the axis rigid.
pub(in crate::panels::inspector) fn cone(
    ui: &mut Ui,
    cone: &mut Option<f32>,
    start: f32,
) -> Option<&'static str> {
    ui.label("cone")
        .on_hover_text("how far a's axis may swing from b's, either way");
    let mut claim = None;
    ui.horizontal(|ui| {
        let mut on = cone.is_some();
        if ui.checkbox(&mut on, "").changed() {
            *cone = on.then_some(start);
            claim = Some("Toggle joint part");
        }
        if let Some(radians) = cone {
            let mut shown = radians.to_degrees();
            let response = ui.add(
                DragValue::new(&mut shown)
                    .speed(0.5)
                    .range(0.0..=180.0)
                    .suffix("°"),
            );
            if response.changed() {
                *radians = shown.to_radians();
            }
            claim = claim.or(active(&response, "Edit joint"));
        } else {
            ui.label(RichText::new("swings freely").weak());
        }
    });
    ui.end_row();
    claim
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edited_axis_stays_unit_and_never_becomes_zero() {
        let before = Vec3::Y;
        assert!((unit_or(Vec3::new(0.0, 2.0, 2.0), before).length() - 1.0).abs() < 1e-6);
        assert_eq!(unit_or(Vec3::ZERO, before), before, "refused, kept");
    }
}
