//! After the solve: each fast body's actual move swept, and put back
//! short of what it would have met.

use fanalor_ecs::hash::FastSet;
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Quat, Vec3};
use fanalor_scene::{BodyType, RigidBody3D, Transform3D};
use parry3d::bounding_volume::BoundingVolume;
use parry3d::math::Pose;
use parry3d::query::{cast_shapes_nonlinear, NonlinearRigidMotion};

use super::{Fast, Predicted};
use crate::colliders::Placed;
use crate::ragdoll::Owners;

/// How far short of what it would meet a swept body is put back, in
/// metres: the next step's contact finds it within the speculative
/// distance, not touching.
const HAIR: f32 = 1e-3;

/// Sweeps each fast body's actual move — from its start to where the
/// solve left it in `world` — against the static colliders of `placed` its
/// fast colliders were not touching at the start (`touching`: pairs of
/// collider entities, the lower first), and puts one that meets something
/// back a hair short of it, velocity kept. Answers how many were put back.
///
/// Only a fast collider is swept, the colliders [`predict`](super::predict) gave a reach:
/// one moving less than half its own thinnest extent is the contacts' to
/// stop, on a fast body as on any.
pub fn sweep_after(
    world: &mut World,
    placed: &[Placed],
    fast: &Predicted,
    touching: &FastSet<(Entity, Entity)>,
) -> usize {
    // Each fast body's move, then the earliest any of its colliders meets
    // something along it.
    let moves: Vec<Option<Move>> = fast.bodies.iter().map(|body| moved(world, body)).collect();
    let mut first = vec![1.0f32; fast.bodies.len()];
    // A ragdoll's part never meets what its ragdoll owns, swept as in
    // the contacts (`crate::ragdoll`).
    let owners = Owners::of(world);
    for &(body, index) in &fast.colliders {
        let Some(movement) = &moves[body] else {
            continue;
        };
        let near = Near {
            placed,
            touching,
            owners: owners.as_ref(),
        };
        first[body] = first[body].min(earliest(world, &placed[index], movement, &near));
    }
    let mut put_back = 0;
    for ((body, first), movement) in fast.bodies.iter().zip(first).zip(moves) {
        let Some(Move { travel, spin, .. }) = movement else {
            continue;
        };
        if first >= 1.0 {
            continue;
        }
        let length = travel.length() + spin.length();
        let back = if length > 0.0 { HAIR / length } else { 0.0 };
        let t = (first - back).max(0.0);
        let rotation = Quat::from_scaled_axis(spin * t) * body.start.rotation;
        if let Some(transform) = world.get_mut::<Transform3D>(body.body) {
            transform.translation = body.start.translation + travel * t;
            transform.rotation = rotation.normalize();
            put_back += 1;
        }
    }
    put_back
}

/// A fast body's actual move this step.
#[derive(Clone, Copy)]
struct Move {
    /// Its frame when the step began.
    start: Pose,
    /// Where the solve left it.
    end: Pose,
    /// How far it travelled.
    travel: Vec3,
    /// Its turn, as a scaled axis.
    spin: Vec3,
}

/// Where the solve left `body`, from where it started; `None` gone or not
/// finite.
fn moved(world: &World, body: &Fast) -> Option<Move> {
    let end = world.get::<Transform3D>(body.body)?;
    let end = Pose::from_parts(end.translation, end.rotation);
    let travel = end.translation - body.start.translation;
    let turn = (end.rotation * body.start.rotation.inverse()).normalize();
    let (axis, angle) = turn.to_axis_angle();
    let spin = axis * shortest(angle);
    (travel.is_finite() && spin.is_finite()).then_some(Move {
        start: body.start,
        end,
        travel,
        spin,
    })
}

/// What a swept collider may meet: every collider of the step, the pairs
/// already touching, and what each ragdoll's parts belong to.
struct Near<'a> {
    placed: &'a [Placed],
    touching: &'a FastSet<(Entity, Entity)>,
    owners: Option<&'a Owners>,
}

/// The earliest fraction of its body's move at which `collider` meets a
/// static collider of `near` it was not touching and does not belong to
/// (a ragdoll's part and its owner's capsule); `1` for none. A kinematic
/// body's collider is not static — it moves this step, and its start pose
/// is not where it will be — so it is left to the contacts, a fast body's
/// reaching ones.
fn earliest(world: &World, collider: &Placed, movement: &Move, near: &Near<'_>) -> f32 {
    let Near {
        placed,
        touching,
        owners,
    } = *near;
    let Move {
        start,
        end,
        travel,
        spin,
    } = *movement;
    let from = start * collider.local;
    let to = end * collider.local;
    let turned = spin.length() * collider.shape.compute_local_bounding_sphere().radius;
    let reach = collider
        .shape
        .compute_aabb(&from)
        .merged(&collider.shape.compute_aabb(&to))
        .loosened(turned + HAIR);
    // Turning about the body's origin, as it was placed at the start.
    let motion = NonlinearRigidMotion::new(
        from,
        from.inverse_transform_point(start.translation),
        travel,
        spin,
    );
    let mut first: f32 = 1.0;
    for other in placed {
        if other.dynamic
            || other.sensor
            || other.owner == collider.owner
            || !other.aabb.intersects(&reach)
            || collider.layers.mask & other.layers.layers == 0
            || other.layers.mask & collider.layers.layers == 0
            || kinematic(world, other.owner)
            || owners.is_some_and(|owners| owners.owns(world, collider, other))
        {
            continue;
        }
        let pair = if collider.entity.index() < other.entity.index() {
            (collider.entity, other.entity)
        } else {
            (other.entity, collider.entity)
        };
        if touching.contains(&pair) {
            continue;
        }
        let still = NonlinearRigidMotion::constant_position(other.pose);
        let Ok(Some(hit)) = cast_shapes_nonlinear(
            &motion,
            &*collider.shape,
            &still,
            &*other.shape,
            0.0,
            first,
            false,
        ) else {
            continue;
        };
        // At the very start is touching, the contacts' to handle.
        if hit.time_of_impact > 0.0 && hit.time_of_impact < first {
            first = hit.time_of_impact;
        }
    }
    first
}

/// Whether `owner` is a kinematic body.
fn kinematic(world: &World, owner: Entity) -> bool {
    world
        .get::<RigidBody3D>(owner)
        .is_some_and(|body| body.body_type == BodyType::Kinematic)
}

/// `angle` as the same turn in (−π, π].
fn shortest(angle: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    let turn = angle.rem_euclid(TAU);
    if turn > PI {
        turn - TAU
    } else {
        turn
    }
}
