//! How many particles, how long they live, which way and how fast they go.

use fanalor_core::egui::{self, DragValue, Ui};
use fanalor_scene::particles::MAX_PARTICLES;
use fanalor_scene::ParticleEmitter3D;

use super::super::active;
use super::super::particles::{degrees, drag};
use super::EDIT;

pub(super) fn show(ui: &mut Ui, emitter: &mut ParticleEmitter3D) -> Option<&'static str> {
    egui::Grid::new("particles3d")
        .num_columns(4)
        .show(ui, |ui| fields(ui, emitter))
        .inner
}

fn fields(ui: &mut Ui, emitter: &mut ParticleEmitter3D) -> Option<&'static str> {
    let mut claim = None;
    ui.label("emitting");
    if ui.checkbox(&mut emitter.emitting, "").changed() {
        claim = claim.or(Some("Toggle emitting"));
    }
    ui.end_row();

    ui.label("rate / s");
    claim = claim.or(drag(ui, &mut emitter.rate, 0.5, 0.0..=10_000.0));
    ui.end_row();

    ui.label("max");
    claim = claim.or(active(
        &ui.add(DragValue::new(&mut emitter.max_particles).range(0..=MAX_PARTICLES)),
        EDIT,
    ));
    ui.end_row();

    ui.label("lifetime s");
    claim = claim.or(drag(ui, &mut emitter.lifetime.0, 0.01, 0.0..=60.0));
    claim = claim.or(drag(ui, &mut emitter.lifetime.1, 0.01, 0.0..=60.0));
    ui.end_row();

    ui.label("speed m / s");
    claim = claim.or(drag(ui, &mut emitter.speed.0, 0.05, -100.0..=100.0));
    claim = claim.or(drag(ui, &mut emitter.speed.1, 0.05, -100.0..=100.0));
    ui.end_row();

    ui.label("direction").on_hover_text(
        "in the emitter's space, its length of no matter; 0, 0, 0 is outward from where each is born",
    );
    for axis in emitter.direction.as_mut() {
        claim = claim.or(drag(ui, axis, 0.01, -1.0..=1.0));
    }
    ui.end_row();

    ui.label("spread °")
        .on_hover_text("how wide the cone round the direction is; 360 is every way");
    claim = claim.or(degrees(ui, &mut emitter.spread, 0.0..=360.0));
    ui.end_row();

    ui.label("acceleration")
        .on_hover_text("in the world's axes for particles in the world's space: y −9.81 falls");
    for axis in emitter.acceleration.as_mut() {
        claim = claim.or(drag(ui, axis, 0.05, -100.0..=100.0));
    }
    ui.end_row();

    ui.label("drag / s")
        .on_hover_text("the share of its speed the air takes: 1 leaves a third after a second");
    claim = claim.or(drag(ui, &mut emitter.drag, 0.01, 0.0..=100.0));
    ui.end_row();
    claim
}
