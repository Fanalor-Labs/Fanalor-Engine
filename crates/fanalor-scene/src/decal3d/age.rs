//! Decals that end.

use fanalor_ecs::{Entity, World};

use super::Decal3D;

/// Ages every decal with a lifetime by `dt` seconds. Returns those whose
/// lifetime is over, for the caller to despawn.
pub fn advance(world: &mut World, dt: f32) -> Vec<Entity> {
    let mut finished = Vec::new();
    if !dt.is_finite() || dt <= 0.0 {
        return finished;
    }
    for (entity, decal) in world.query_mut::<Decal3D>() {
        // One that stays has no age to keep.
        if decal.lifetime.is_none() {
            continue;
        }
        decal.state.age += dt;
        if decal.is_finished() {
            finished.push(entity);
        }
    }
    finished
}
