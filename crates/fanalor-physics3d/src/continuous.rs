//! A fast body is stopped ahead of the solve, and swept after it.
//!
//! A step collides once, at the poses it starts from, then moves every
//! body by its solved velocity: a body crossing more than its own size in
//! a step can begin on one side of a wall and end on the other with no
//! contact ever found. The 2D design closes it (docs/decisions/
//! d091-a-fast-body-is-stopped-ahead-of-the-solve-and.md), Box2D v3's
//! split, on by default ([`SolverParams::continuous`]):
//!
//! - **Before the solve** ([`predict`]): a *fast* body — one whose
//!   predicted move (velocity plus a step of gravity, and its turn times
//!   its reach) is more than half its thinnest extent — has its bounds
//!   swept over that move and its pairs looked at that much further
//!   ([`Placed::reach`]). parry's manifolds then hold points still apart,
//!   and the solver already closes a positive separation exactly and no
//!   further: a rigid stop in the step it happens, with friction and
//!   restitution as any contact has. 3D's contacts are speculative already
//!   (within [`SolverParams::speculative_distance`]); a fast body only
//!   looks further. Contacts further than the speculative distance are
//!   solved, not reported: about to happen is not touching.
//! - **After the solve** ([`sweep_after`]): each fast body's actual move —
//!   knocked off its predicted path, or turning — is swept (parry's
//!   nonlinear time of impact, the turn included) against the static
//!   colliders it was not already touching — not a kinematic body's,
//!   which moves this step and is left to the contacts — and one that still meets
//!   something is moved back to a hair short of it, its velocity kept; the
//!   next step's contact stops it. A pair already touching at the start is
//!   the contacts' to handle, as 2D leaves an overlap to them.
//!
//! [`SolverParams::continuous`]: crate::SolverParams::continuous
//! [`SolverParams::speculative_distance`]: crate::SolverParams::speculative_distance

use fanalor_ecs::hash::{FastMap, FastSet};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Quat, Vec3};
use fanalor_scene::{BodyType, RigidBody3D, Transform3D};
use parry3d::bounding_volume::{Aabb, BoundingVolume};
use parry3d::math::Pose;
use parry3d::query::{cast_shapes_nonlinear, NonlinearRigidMotion};

use crate::colliders::Placed;
use crate::sleep::Sleep;

/// How far short of what it would meet a swept body is put back, in
/// metres: the next step's contact finds it within the speculative
/// distance, not touching.
const HAIR: f32 = 1e-3;

/// A fast body this step: where it started, so its actual move can be
/// swept once the solve has moved it.
#[derive(Debug, Clone, Copy)]
pub struct Fast {
    /// The body.
    pub body: Entity,
    /// Its frame when the step began.
    pub start: Pose,
}

/// What [`predict`] found fast this step.
#[derive(Debug, Default, Clone)]
pub struct Predicted {
    /// Each fast body, once.
    pub bodies: Vec<Fast>,
    /// Each fast collider: its body's index in `bodies`, and its own in
    /// the placed colliders. What [`sweep_after`] sweeps.
    pub colliders: Vec<(usize, usize)>,
}

impl Predicted {
    /// Whether nothing is fast this step.
    pub fn is_empty(&self) -> bool {
        self.bodies.is_empty()
    }
}

/// Marks every fast collider of an awake dynamic body in `placed` — awake
/// by `sleep`, every body when nothing sleeps (`None`): its
/// [`Placed::reach`] set to how far its body may carry it this step, its
/// bounds swept over that move. Answers the fast bodies, each once, and
/// their fast colliders.
///
/// A step with nothing fast builds nothing: a body's move is worked out
/// once per run of its colliders (a compound's are placed together; one
/// placed apart is worked out again, the same answer), and the lookup
/// that keeps each fast body once is only made for a collider found fast.
pub fn predict(
    world: &World,
    placed: &mut [Placed],
    sleep: Option<&Sleep>,
    gravity: Vec3,
    dt: f32,
) -> Predicted {
    let mut found = Predicted::default();
    let mut known: FastMap<Entity, usize> = FastMap::default();
    let mut last: Option<(Entity, Option<(Vec3, f32)>)> = None;
    for (index, collider) in placed.iter_mut().enumerate() {
        if !collider.dynamic || collider.sensor {
            continue;
        }
        let owner = collider.owner;
        let movement = match last {
            Some((was, movement)) if was == owner => movement,
            _ => {
                let movement = predicted(world, sleep, owner, gravity, dt);
                last = Some((owner, movement));
                movement
            }
        };
        let Some((motion, spin)) = movement else {
            continue;
        };
        // The collider's reach from its body's origin, which it turns about.
        let turned = if spin > 0.0 {
            spin * (collider.shape.compute_local_bounding_sphere().radius
                + collider.local.translation.length())
        } else {
            0.0
        };
        let travel = motion.length() + turned;
        let local = collider.shape.compute_local_aabb();
        let thinnest = ((local.maxs - local.mins) * 0.5).min_element();
        // Not fast, or not a number: left to the contacts.
        if travel.is_nan() || travel <= thinnest {
            continue;
        }
        collider.reach = travel;
        let end = Aabb::new(collider.aabb.mins + motion, collider.aabb.maxs + motion);
        collider.aabb = collider.aabb.merged(&end).loosened(turned);
        let start = collider.frame;
        let body = *known.entry(owner).or_insert_with(|| {
            found.bodies.push(Fast { body: owner, start });
            found.bodies.len() - 1
        });
        found.colliders.push((body, index));
    }
    found
}

/// How far `body` moves this step if nothing stops it, and how far it
/// turns, in radians; `None` asleep, gone or not finite.
fn predicted(
    world: &World,
    sleep: Option<&Sleep>,
    body: Entity,
    gravity: Vec3,
    dt: f32,
) -> Option<(Vec3, f32)> {
    if sleep.is_some_and(|sleep| sleep.is_asleep(body)) {
        return None;
    }
    let rigid = world.get::<RigidBody3D>(body)?;
    if rigid.body_type != BodyType::Dynamic {
        return None;
    }
    let free = Vec3::new(
        (!rigid.lock_translation[0]) as u8 as f32,
        (!rigid.lock_translation[1]) as u8 as f32,
        (!rigid.lock_translation[2]) as u8 as f32,
    );
    let velocity = (rigid.velocity + gravity * rigid.gravity_scale * dt) * free;
    let motion = velocity * dt;
    let spin = rigid.angular_velocity.length() * dt;
    (motion.is_finite() && spin.is_finite()).then_some((motion, spin))
}

/// Sweeps each fast body's actual move — from its start to where the
/// solve left it in `world` — against the static colliders of `placed` its
/// fast colliders were not touching at the start (`touching`: pairs of
/// collider entities, the lower first), and puts one that meets something
/// back a hair short of it, velocity kept. Answers how many were put back.
///
/// Only a fast collider is swept, the colliders [`predict`] gave a reach:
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
    for &(body, index) in &fast.colliders {
        let Some(movement) = &moves[body] else {
            continue;
        };
        first[body] = first[body].min(earliest(world, &placed[index], movement, placed, touching));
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

/// The earliest fraction of its body's move at which `collider` meets a
/// static collider of `placed` it was not touching; `1` for none. A
/// kinematic body's collider is not static — it moves this step, and its
/// start pose is not where it will be — so it is left to the contacts, a
/// fast body's reaching ones.
fn earliest(
    world: &World,
    collider: &Placed,
    movement: &Move,
    placed: &[Placed],
    touching: &FastSet<(Entity, Entity)>,
) -> f32 {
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
