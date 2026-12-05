//! Pushing: a character walking into a dynamic body shoves it.
//!
//! 2D's push (docs/decisions/d089-characters-are-cast-and-slid-not-simulated.md,
//! stage 123) in three dimensions: an impulse along the contact's normal,
//! into the body, at the contact point — so a crate pushed high tips — of
//! just enough to bring that point up to the speed the character moves into
//! it, and never more than `push_force × delta`. Mass and inertia are the
//! solver's own (`SolverBody::from_body`, the compound weighed as a step
//! weighs it), so a heavier crate takes the same impulse with less speed.
//! The move still stops at the body: it moves when the step that follows
//! integrates it, never pushed into a wall through the character.

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec3;
use fanalor_scene::{BodyType, RigidBody3D};

use crate::body::SolverBody;
use crate::colliders::Placed;
use crate::query3d::{gather, QueryFilter, ShapeHit3D};
use crate::{usable, PhysicsWorld3D};

use super::slide::Mover;

/// A dynamic body met during a move, to be pushed once the move is over.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Push {
    /// The body.
    pub entity: Entity,
    /// The body's surface normal where they met, towards the character.
    pub normal: Vec3,
    /// Where they met, in the world.
    pub point: Vec3,
    /// How fast the character was moving into the body.
    pub speed: f32,
    /// Whether the body was the floor: landed on and pressed, but the
    /// character's own speed into a floor is taken off as on any floor.
    pub floor: bool,
}

impl Mover<'_> {
    /// The push the character, moving at `velocity`, gives what `hit` met —
    /// `None` for anything but a dynamic body, a character not moving into
    /// it, or the floor it already stood on: what presses into that is only
    /// the step's pull of gravity, and pressing a crate with it every step
    /// would keep it from ever sleeping.
    pub(super) fn push(
        &self,
        hit: &ShapeHit3D,
        velocity: Vec3,
        floor: bool,
        standing_on: Option<Entity>,
    ) -> Option<Push> {
        if floor && standing_on == Some(hit.entity) {
            return None;
        }
        let speed = -velocity.dot(hit.normal);
        if speed.is_nan() || speed <= 0.0 {
            return None;
        }
        let body = self.world.get::<RigidBody3D>(hit.body)?;
        if body.body_type != BodyType::Dynamic {
            return None;
        }
        hit.point.is_finite().then_some(Push {
            entity: hit.body,
            normal: hit.normal,
            point: hit.point,
            speed,
            floor,
        })
    }
}

/// Adds `push` to `pushes`, or keeps the harder of two on one body: a move
/// sliding along a body meets it more than once.
pub(super) fn record(pushes: &mut Vec<Push>, push: Push) {
    match pushes.iter_mut().find(|known| known.entity == push.entity) {
        Some(known) if known.speed < push.speed => *known = push,
        Some(_) => {}
        None => pushes.push(push),
    }
}

/// Pushes every body in `pushes` with up to `force × delta`, and gives
/// `velocity` back, into a wall that is a body, the speed that body was
/// already moving away at — what the last step's pushes achieved, after the
/// solver had its say: a light crate is walked on at about full speed, a
/// heavy one at its own pace, one pinned against a wall takes it all. A
/// body gone since the move found it is skipped.
pub(super) fn apply(
    world: &mut World,
    physics: &PhysicsWorld3D,
    pushes: &[Push],
    force: f32,
    delta: f32,
    velocity: &mut Vec3,
) {
    let limit = force * delta;
    if !limit.is_finite() || limit <= 0.0 || pushes.is_empty() {
        return;
    }
    // Every collider of every body pushed, for their mass: a crate's
    // compound, weighed as the step weighs it, layers or not.
    let all = gather(world, physics.shapes(), &QueryFilter::new(), None);
    for push in pushes {
        let Some(kept) = shove(world, &all, push, limit) else {
            continue;
        };
        if push.floor {
            continue;
        }
        let into = -push.normal;
        let short = kept - velocity.dot(into);
        if short > 0.0 {
            *velocity += into * short;
        }
    }
}

/// Gives `push`'s body an impulse of at most `limit`, and answers the speed
/// its contact point was moving at along the push before it — no more than
/// the character's. `None` when the body is gone or cannot be moved.
fn shove(world: &mut World, all: &[Placed], push: &Push, limit: f32) -> Option<f32> {
    let transform = usable::world_pose(world, push.entity).ok()?;
    let mut body = *world.get::<RigidBody3D>(push.entity)?;
    if !(body.velocity.is_finite() && body.angular_velocity.is_finite()) {
        return None;
    }
    let compound: Vec<&Placed> = all
        .iter()
        .filter(|placed| placed.owner == push.entity && !placed.sensor)
        .collect();
    let solver = SolverBody::from_body(push.entity, &body, &transform, &compound);
    let into = -push.normal;
    let arm = push.point - solver.centre;
    let spin = solver.inverse_inertia * arm.cross(into);
    let resistance = into.dot(solver.inverse_mass * into) + spin.cross(arm).dot(into);
    if resistance.is_nan() || resistance <= 0.0 {
        return None;
    }
    let moving = solver.velocity_at(arm).dot(into);
    let wanted = push.speed - moving;
    let impulse = (wanted / resistance).clamp(0.0, limit);
    if impulse > 0.0 {
        body.velocity += solver.inverse_mass * into * impulse;
        body.angular_velocity += spin * impulse;
        if let Some(component) = world.get_mut::<RigidBody3D>(push.entity) {
            component.velocity = body.velocity;
            component.angular_velocity = body.angular_velocity;
        }
    }
    Some(moving.clamp(0.0, push.speed))
}
