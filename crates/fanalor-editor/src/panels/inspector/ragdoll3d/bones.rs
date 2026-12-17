//! A ragdoll's bones, a row each: the joint it drives, its shape, where
//! the shape sits in the joint's space, its mass, its link to the bone
//! above and the rest the link is measured from — and a bone added or
//! taken out.

use fanalor_core::egui::{self, DragValue, RichText, TextEdit, Ui};
use fanalor_render::glam::Quat;
use fanalor_scene::{BodyType, Collider3D, Ragdoll3D, RagdollBone3D, RigidBody3D, Transform3D};

use super::super::{active, collider3d};
use super::link;

/// The undo entry an edit of a bone is.
pub(super) const BONE: &str = "Edit ragdoll bone";

/// The bones' rows under a header counting them; what to call the edit
/// one of them is in the middle of, if any.
pub(super) fn show(ui: &mut Ui, ragdoll: &mut Ragdoll3D) -> Option<&'static str> {
    let mut claim = None;
    let mut remove = None;
    egui::CollapsingHeader::new(format!("{} bones", ragdoll.bones.len()))
        .id_salt("ragdoll3d_bones")
        .show(ui, |ui| {
            for (at, bone) in ragdoll.bones.iter_mut().enumerate() {
                // Salted by the place: an edit of one row must not reach
                // another.
                ui.push_id(("ragdoll3d_bone", at), |ui| {
                    let name = bone.joint.rsplit('/').next().unwrap_or_default();
                    let title = format!("{at}  {name} — {}", bone.shape.kind());
                    egui::CollapsingHeader::new(title)
                        .id_salt("bone")
                        .show(ui, |ui| {
                            claim = claim.or(rows(ui, bone));
                            if ui
                                .small_button("remove")
                                .on_hover_text(
                                    "takes its body out; the bones under it hang from the \
                                     nearest bone above",
                                )
                                .clicked()
                            {
                                remove = Some(at);
                            }
                        });
                });
            }
            if ui
                .small_button("add bone")
                .on_hover_text("a 10 cm ball of 1 kg: name its joint's path")
                .clicked()
            {
                ragdoll.bones.push(RagdollBone3D::default());
                claim = Some(BONE);
            }
        });
    if let Some(at) = remove.filter(|&at| at < ragdoll.bones.len()) {
        ragdoll.bones.remove(at);
        claim = Some(BONE);
    }
    claim
}

/// One bone's rows.
fn rows(ui: &mut Ui, bone: &mut RagdollBone3D) -> Option<&'static str> {
    let mut claim = None;
    egui::Grid::new("ragdoll3d_bone_rows")
        .num_columns(2)
        .show(ui, |ui| {
            ui.label("joint")
                .on_hover_text("the joint it drives, by path from the ragdoll's root");
            let response = ui.add(
                TextEdit::singleline(&mut bone.joint)
                    .hint_text("Import/Hips/Spine")
                    .desired_width(160.0),
            );
            claim = claim.or(active(&response, BONE));
            ui.end_row();
            ui.label("shape")
                .on_hover_text("the body's shape, in the joint's space");
            let mut kind = bone.shape.kind();
            egui::ComboBox::from_id_salt("ragdoll3d_shape")
                .selected_text(kind)
                .show_ui(ui, |ui| {
                    for option in collider3d::KINDS {
                        ui.selectable_value(&mut kind, option, option);
                    }
                });
            if kind != bone.shape.kind() {
                bone.shape = collider3d::converted(&bone.shape, kind);
                claim = Some(BONE);
            }
            ui.end_row();
            claim = claim.or(collider3d::sizes(ui, &mut bone.shape).map(|_| BONE));
            // A part is a dynamic body: what such a body refuses, it does.
            let part = RigidBody3D {
                body_type: BodyType::Dynamic,
                ..RigidBody3D::default()
            };
            if let Some(problem) = Collider3D::new(bone.shape.clone()).problem(Some(&part)) {
                ui.label("");
                ui.label(RichText::new(problem).color(ui.visuals().warn_fg_color));
                ui.end_row();
            }
            ui.label("offset")
                .on_hover_text("where the shape's centre sits in the joint's space");
            ui.horizontal(|ui| {
                for axis in bone.offset.as_mut().iter_mut() {
                    claim = claim.or(active(&ui.add(DragValue::new(axis).speed(0.01)), BONE));
                }
            });
            ui.end_row();
            claim = claim.or(turn(
                ui,
                "turn",
                "how the shape is turned in the joint's space: a capsule stands up its y",
                &mut bone.rotation,
            ));
            ui.label("mass");
            let response = ui.add(
                DragValue::new(&mut bone.mass)
                    .speed(0.1)
                    .range(0.001..=f32::MAX)
                    .suffix(" kg"),
            );
            claim = claim.or(active(&response, BONE));
            ui.end_row();
            claim = claim.or(link::show(ui, &mut bone.link).map(|_| BONE));
            claim = claim.or(turn(
                ui,
                "rest",
                "the joint's turn in its parent bone's joint's frame where the link stands \
                 at zero: the skeleton as authored",
                &mut bone.rest,
            ));
        });
    if bone.joint.is_empty() {
        ui.label(RichText::new("no joint named: the ragdoll would not fall").weak());
    }
    claim
}

/// A row for a turn, shown as Euler angles in degrees in the transform's
/// YXZ order.
fn turn(ui: &mut Ui, label: &str, hint: &str, rotation: &mut Quat) -> Option<&'static str> {
    ui.label(label).on_hover_text(hint);
    let mut claim = None;
    ui.horizontal(|ui| {
        let before = Transform3D {
            rotation: *rotation,
            ..Default::default()
        }
        .euler_degrees();
        let mut shown = before;
        for value in [&mut shown.x, &mut shown.y, &mut shown.z] {
            let response = ui.add(DragValue::new(value).speed(0.5).suffix("°"));
            claim = claim.or(active(&response, BONE));
        }
        if shown != before {
            *rotation = Transform3D::from_euler_degrees(shown).rotation;
        }
    });
    ui.end_row();
    claim
}
