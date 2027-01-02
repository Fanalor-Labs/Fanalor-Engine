//! Where round the emitter its particles are born.

use fanalor_core::egui::{self, DragValue, Ui};
use fanalor_scene::format::serial_tree::Step;
use fanalor_scene::particles3d::EmitShape3D;
use fanalor_scene::ParticleEmitter3D;

use super::super::{active, mixed};

const EDIT: &str = "Edit emission shape";

pub(super) fn show(ui: &mut Ui, emitter: &mut ParticleEmitter3D) -> Option<&'static str> {
    let mut claim = None;
    ui.horizontal(|ui| {
        ui.label("emit from");
        egui::ComboBox::from_id_salt("particle3d_shape")
            .selected_text(emitter.shape.label())
            .show_ui(ui, |ui| {
                let current = std::mem::discriminant(&emitter.shape);
                for shape in EmitShape3D::ALL {
                    let same = current == std::mem::discriminant(&shape);
                    if !ui.selectable_label(same, shape.label()).clicked() {
                        continue;
                    }
                    mixed::touch_variant(ui, ParticleEmitter3D::NAME, vec![Step::Field("shape")]);
                    if !same {
                        emitter.shape = shape;
                        claim = Some(EDIT);
                    }
                }
            });
    });
    let mut size = |ui: &mut Ui, label: &str, value: &mut f32| {
        ui.label(label);
        claim = claim.or(active(
            &ui.add(DragValue::new(value).speed(0.01).range(0.0..=1000.0)),
            EDIT,
        ));
    };
    ui.horizontal(|ui| match &mut emitter.shape {
        EmitShape3D::Point => {}
        EmitShape3D::Sphere { radius } => size(ui, "radius", radius),
        EmitShape3D::Box { half_extents } => {
            size(ui, "half x", &mut half_extents.x);
            size(ui, "y", &mut half_extents.y);
            size(ui, "z", &mut half_extents.z);
        }
        EmitShape3D::Cone { radius, height } => {
            size(ui, "radius", radius);
            size(ui, "height", height);
        }
        EmitShape3D::Ring { inner, outer } => {
            size(ui, "inner", inner);
            size(ui, "outer", outer);
        }
    });
    claim
}
