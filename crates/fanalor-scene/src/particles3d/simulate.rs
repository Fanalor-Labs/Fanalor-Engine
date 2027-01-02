//! A frame of every 3D emitter: its particles moved on, then those it owes.

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Affine3A;

use super::emit::emit;
use super::motion::Coast;
use super::ParticleEmitter3D;
use crate::hierarchy::world_matrix_3d;
use crate::particles::MAX_STEP;

/// Advances every 3D emitter by `dt` seconds. Returns the one-shot emitters
/// that have finished, for the caller to despawn.
pub fn advance(world: &mut World, dt: f32) -> Vec<Entity> {
    advance_where(world, dt, |_| true)
}

/// [`advance`] for only the emitters `which` picks — an editor previewing
/// the selected emitter while the rest of the scene holds still. The
/// finished one-shots it returns are among those.
pub fn advance_where(world: &mut World, dt: f32, which: impl Fn(Entity) -> bool) -> Vec<Entity> {
    if !dt.is_finite() || dt <= 0.0 {
        return Vec::new();
    }
    let dt = dt.min(MAX_STEP);
    // Each emitter's own chain, not the whole world's transforms: a level
    // has thousands of meshes and a few torches.
    let placed: Vec<(Entity, Affine3A)> = world
        .query::<ParticleEmitter3D>()
        .filter(|(entity, _)| which(*entity))
        .map(|(entity, _)| (entity, world_matrix_3d(world, entity)))
        .collect();
    let mut finished = Vec::new();
    for (entity, matrix) in placed {
        let Some(emitter) = world.get_mut::<ParticleEmitter3D>(entity) else {
            continue;
        };
        step(emitter, dt);
        emit(emitter, entity, matrix, dt);
        if emitter.is_finished() {
            finished.push(entity);
        }
    }
    finished
}

/// Ages and moves the living, and lets go of the dead.
fn step(emitter: &mut ParticleEmitter3D, dt: f32) {
    let mut particles = std::mem::take(&mut emitter.state.particles);
    let coast = Coast::new(emitter, dt);
    for particle in &mut particles {
        coast.carry(particle);
    }
    // One flung past what a number holds goes with the dead: it would be
    // drawn nowhere, and the emitter's bounds with it.
    particles.retain(|p| p.age < p.lifetime && p.position.is_finite());
    emitter.state.particles = particles;
}
