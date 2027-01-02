//! Making a teleport start where it lands.

use fanalor_ecs::{Entity, World};

use super::{TickPoses, Ticked};
use crate::hierarchy::descendants;
use crate::{ParticleEmitter3D, Transform2D, Transform3D};

/// Makes `entity`, and every interpolated entity under it, start its blend
/// where it is now: for a teleport, which would otherwise slide from the
/// old pose to the new one over a tick. Godot's
/// `reset_physics_interpolation`, which reaches the children too.
///
/// Call it after setting the new transform — in the fixed tick, before
/// the step, the tick then moves on from where it landed; anywhere else,
/// the frame draws it there. Does nothing to an entity with no ticks
/// remembered (interpolation off, not simulating, just spawned): it is
/// drawn where it is already.
///
/// A [`ParticleEmitter3D`] among them starts where it is too: no particle
/// is born along the jump. That holds with interpolation off.
pub fn reset_interpolation(world: &mut World, entity: Entity) {
    let mut reached = descendants(world, entity);
    reached.insert(0, entity);
    for each in reached {
        reset::<Transform2D>(world, each);
        reset::<Transform3D>(world, each);
        if let Some(emitter) = world.get_mut::<ParticleEmitter3D>(each) {
            emitter.state.pose = None;
        }
    }
}

fn reset<T: Ticked>(world: &mut World, entity: Entity) {
    let Some(pose) = world.get::<T>(entity).copied() else {
        return;
    };
    if let Some(poses) = world.get_mut::<TickPoses<T>>(entity) {
        *poses = TickPoses::at(pose);
    }
}
