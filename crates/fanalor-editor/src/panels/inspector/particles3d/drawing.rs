//! Which way the particles face, how they blend, whether they are lit, how
//! they meet what is opaque and whose space they are in.

use fanalor_core::egui::{self, Ui};
use fanalor_scene::format::serial_tree::Step;
use fanalor_scene::particles3d::{ParticleBlend3D, ParticleFacing3D};
use fanalor_scene::ParticleEmitter3D;

use super::super::mixed;
use super::super::particles::drag;
use super::EDIT;

pub(super) fn show(ui: &mut Ui, emitter: &mut ParticleEmitter3D) -> Option<&'static str> {
    egui::Grid::new("particles3d_drawing")
        .num_columns(2)
        .show(ui, |ui| fields(ui, emitter))
        .inner
}

fn fields(ui: &mut Ui, emitter: &mut ParticleEmitter3D) -> Option<&'static str> {
    let mut claim = None;
    ui.label("faces");
    egui::ComboBox::from_id_salt("particle3d_facing")
        .selected_text(emitter.facing.label())
        .show_ui(ui, |ui| {
            let current = std::mem::discriminant(&emitter.facing);
            for facing in ParticleFacing3D::ALL {
                let same = current == std::mem::discriminant(&facing);
                if !ui.selectable_label(same, facing.label()).clicked() {
                    continue;
                }
                mixed::touch_variant(ui, ParticleEmitter3D::NAME, vec![Step::Field("facing")]);
                if !same {
                    emitter.facing = facing;
                    claim = Some(EDIT);
                }
            }
        });
    ui.end_row();

    if let ParticleFacing3D::Motion { stretch } = &mut emitter.facing {
        ui.label("stretch s")
            .on_hover_text("seconds of its motion added to its length");
        claim = claim.or(drag(ui, stretch, 0.005, 0.0..=10.0));
        ui.end_row();
    }

    ui.label("blend");
    let before = emitter.blend;
    egui::ComboBox::from_id_salt("particle3d_blend")
        .selected_text(blend_label(before))
        .show_ui(ui, |ui| {
            for blend in [ParticleBlend3D::Alpha, ParticleBlend3D::Additive] {
                if ui
                    .selectable_value(&mut emitter.blend, blend, blend_label(blend))
                    .clicked()
                {
                    mixed::touch(ui, ParticleEmitter3D::NAME, vec![Step::Field("blend")]);
                }
            }
        })
        .response
        .on_hover_text("alpha covers what is behind: smoke; additive adds light to it: fire");
    if emitter.blend != before {
        claim = claim.or(Some(EDIT));
    }
    ui.end_row();

    for (label, hover, value) in [
        (
            "lit",
            "by the sun and the ambient: no shadow falls on it, and no lamp reaches it",
            &mut emitter.lit,
        ),
        (
            "world space",
            "particles stay where they were born rather than travel with the emitter",
            &mut emitter.world_space,
        ),
        (
            "one shot",
            "its entity goes once it is not emitting and its last particle is gone",
            &mut emitter.one_shot,
        ),
    ] {
        ui.label(label).on_hover_text(hover);
        if ui.checkbox(value, "").changed() {
            claim = claim.or(Some(EDIT));
        }
        ui.end_row();
    }

    ui.label("soft m").on_hover_text(
        "metres before an opaque surface it fades over, for smoke that meets a floor; \
         0 is a hard edge; nothing where the project's ambient occlusion is off",
    );
    claim = claim.or(drag(ui, &mut emitter.soft, 0.01, 0.0..=64.0));
    ui.end_row();
    claim
}

fn blend_label(blend: ParticleBlend3D) -> &'static str {
    match blend {
        ParticleBlend3D::Alpha => "alpha",
        ParticleBlend3D::Additive => "additive",
    }
}
