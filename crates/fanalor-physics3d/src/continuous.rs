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

use fanalor_ecs::hash::FastMap;
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec3;
use fanalor_scene::{BodyType, RigidBody3D};
use parry3d::bounding_volume::{Aabb, BoundingVolume};
use parry3d::math::Pose;

use crate::colliders::Placed;
use crate::sleep::Sleep;

mod sweep;

pub use sweep::sweep_after;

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
