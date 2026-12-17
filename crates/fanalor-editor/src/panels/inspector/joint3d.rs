//! A 3D joint's kind, what it joins, its anchors and reference, the parts
//! of its kind and what breaks it — the 2D joint section's twin, sharing
//! its rows.

use fanalor_core::egui::{self, DragValue, RichText, Ui};
use fanalor_ecs::{Entity, World};
use fanalor_scene::format::serial_tree::Step;
use fanalor_scene::{Joint3D, JointKind3D};

use super::joint::rows::threshold;
use super::joint::{ends_of, Ends};
use super::{active, mixed};

mod kinds;
pub(super) mod rows;

/// The section's rows for `joint`, which joins `ends`; what to call the
/// edit one of them is in the middle of, if any.
pub(super) fn show(ui: &mut Ui, joint: &mut Joint3D, ends: &Ends) -> Option<&'static str> {
    ui.label(RichText::new("Joint 3D").strong())
        .on_hover_text("holds two 3D bodies together, or one to the world, as the physics steps");
    ui.label(RichText::new(format!("joins {} to {}", ends.a, ends.b)).weak());
    let mut claim = None;

    let mut kind = joint.kind.name();
    egui::ComboBox::from_id_salt("joint3d_kind")
        .selected_text(kind)
        .show_ui(ui, |ui| {
            for name in JointKind3D::NAMES {
                if ui.selectable_value(&mut kind, name, name).clicked() {
                    mixed::touch_variant(ui, Joint3D::NAME, vec![Step::Field("kind")]);
                }
            }
        });
    if kind != joint.kind.name() {
        joint.kind = JointKind3D::named(kind);
        joint.impulses = Default::default();
        claim = Some("Set joint kind");
    }
    let target = matches!(joint.kind, JointKind3D::Mouse { .. });

    egui::Grid::new("joint3d").num_columns(2).show(ui, |ui| {
        for (label, anchor, hint) in [
            (
                "anchor on a",
                &mut joint.anchor_a,
                "where on a, in its own space",
            ),
            (
                if target { "target" } else { "anchor on b" },
                &mut joint.anchor_b,
                "where on b, in its own space — or the point in the world",
            ),
        ] {
            ui.label(label).on_hover_text(hint);
            ui.horizontal(|ui| {
                for value in [&mut anchor.x, &mut anchor.y, &mut anchor.z] {
                    claim = claim.or(active(
                        &ui.add(DragValue::new(value).speed(0.01)),
                        "Move joint anchor",
                    ));
                }
            });
            ui.end_row();
        }
        if !target {
            claim = claim.or(rows::reference(ui, &mut joint.reference));
        }
        ui.label("collide");
        if ui
            .checkbox(&mut joint.collide_connected, "")
            .on_hover_text("whether the two bodies still collide with each other")
            .changed()
        {
            claim = claim.or(Some("Toggle joint collision"));
        }
        ui.end_row();

        claim = claim.or(kinds::show(ui, &mut joint.kind));
        claim = claim.or(threshold(
            ui,
            "break force",
            "past this force, in newtons, the joint breaks: it is removed and the game told",
            &mut joint.break_force,
            1000.0,
        ));
        claim = claim.or(threshold(
            ui,
            "break torque",
            "past this torque, in newton-metres, the joint breaks",
            &mut joint.break_torque,
            1000.0,
        ));
    });
    claim
}

/// What a 3D joint on `entity` joins, as the inspector names them.
pub(super) fn ends(world: &World, entity: Entity) -> Ends {
    match world.get::<Joint3D>(entity) {
        Some(j) => ends_of(world, j.a, j.b),
        None => Ends {
            a: String::new(),
            b: String::new(),
        },
    }
}
