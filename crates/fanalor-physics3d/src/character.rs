//! Moving a 3D character: a velocity in, a move that stops at what it
//! meets and slides along it.
//!
//! Godot's `CharacterBody3D.move_and_slide`, on [`query3d`]'s cast, and
//! 2D's design in three dimensions (docs/decisions/
//! d089-characters-are-cast-and-slid-not-simulated.md): cast the collider
//! grown by the skin along the motion, stop at the first surface, take the
//! part of the motion that went into it off what is left — and off the
//! velocity, so a fall ends on landing and a jump on a ceiling — and cast
//! again, up to `max_slides` times. Each surface is a floor, a wall or a
//! ceiling by its normal's angle from `up`. On the ground a leaning wall is
//! slid along as if upright (Godot's `floor_block_on_wall`); in the air it
//! is slid down. Where two surfaces meet in a crease the move runs along
//! the crease, and stops where there is none.
//!
//! A wall met on the ground is first tried as a step (`step.rs`); a
//! character that stood on a floor and is not moving up reaches down by
//! `snap` for one afterwards; with `constant_speed_on_slopes` a walk runs
//! along a floor covering the same ground across (`slope.rs`); with a
//! `push_force` the dynamic bodies it walks into are shoved once the move
//! is over (`push.rs`). Before all of it, it is carried by the floor it
//! stood on — however far that has moved and turned since (`carry.rs`).
//!
//! A character put where its own move did not take it — a prediction
//! rolled back to the server's state — has its contact re-derived there by
//! [`refresh_contact`], a move of nothing.
//!
//! The character's colliders — the one on its entity and every one of the
//! model under it — are an obstacle to the bodies the step moves, never to
//! its own cast. Only the collider on its entity is cast, and it must be
//! convex.
//!
//! [`query3d`]: crate::query3d

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec3;
use fanalor_scene::{
    CharacterBody3D, CharacterContact3D, Collider3D, CollisionLayers, Transform3D,
};
use parry3d::bounding_volume::BoundingVolume;

use crate::query3d::{self, QueryFilter, ShapeHit3D};
use crate::{shape, usable, PhysicsWorld3D};

mod carry;
mod inflated;
mod ledge;
mod push;
mod refresh;
mod slide;
mod slope;
mod snap;
mod step;

pub use refresh::refresh_contact;
use slide::Mover;

/// Below this, in metres, a motion is no motion.
const STILL: f32 = 1e-6;

/// An overlap shallower than this is a touch: pushing out of it would only
/// chase rounding. The cast's own.
const TOUCH: f32 = query3d::TOUCH;

/// What one move did.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Slide3D {
    /// The velocity, less what went into the surfaces met — the one to keep
    /// for the next tick.
    pub velocity: Vec3,
    /// What it touched, also stored on the component.
    pub contact: CharacterContact3D,
    /// Every surface met, in order.
    pub hits: Vec<ShapeHit3D>,
}

/// Moves the character `entity` by `velocity` for `delta` seconds, among
/// the colliders of `world` as `physics` built them.
///
/// `None`, moving nothing, unless the entity has a [`CharacterBody3D`], a
/// convex [`Collider3D`] and a [`Transform3D`] the step can simulate (a
/// root, finite) — the step says why once, for its collider. It looks at
/// the layers its `CollisionLayers` mask names, as a body would, and never
/// at itself, its own compound or sensors. Call it from the fixed tick,
/// with the world's gravity (`Tick::gravity_3d`) added to `velocity`.
pub fn move_and_slide(
    world: &mut World,
    physics: &PhysicsWorld3D,
    entity: Entity,
    velocity: Vec3,
    delta: f32,
) -> Option<Slide3D> {
    let body = world.get::<CharacterBody3D>(entity)?.clone();
    let collider = world.get::<Collider3D>(entity)?.clone();
    let Ok(mut at) = usable::world_pose(world, entity) else {
        log::debug!("{entity:?}'s CharacterBody3D cannot move: its transform cannot be simulated");
        return None;
    };
    let skin = if body.skin.is_finite() {
        body.skin.max(0.0)
    } else {
        0.0
    };
    let geometry = match inflated::inflated(world, physics, entity, &collider, at.scale, skin) {
        Ok(geometry) => geometry,
        Err(why) => {
            log::debug!("{entity:?}'s CharacterBody3D cannot move: {why}");
            return None;
        }
    };
    let mask = world
        .get::<CollisionLayers>(entity)
        .map_or(CollisionLayers::ALL, |layers| layers.mask);
    let filter = QueryFilter::new().looking_at(mask).excluding(entity);
    let up = body.up_direction();
    let delta = if delta.is_finite() {
        delta.max(0.0)
    } else {
        0.0
    };
    let velocity = if velocity.is_finite() {
        velocity
    } else {
        Vec3::ZERO
    };

    // Carried first, by the floor it stood on: a platform that moved under
    // it, or into it, takes it along. Put there outright — a wall it was
    // carried into is pushed out of by the move that follows.
    let (carried, turned) = carry::carry(world, &body.contact, at.translation);
    at.translation += carried;
    if body.carry_rotation {
        at.rotation = (carry::about(turned, up) * at.rotation).normalize();
    }

    // Everything the whole move could reach, gathered once: each cast of
    // the move looks only at these.
    let reach = velocity.length() * delta
        + finite_or_zero(body.step_height)
        + finite_or_zero(body.snap)
        + 2.0 * skin
        + TOUCH;
    let bounds = geometry
        .compute_aabb(&shape::pose(&at, collider.offset))
        .loosened(reach);
    let mut candidates = query3d::gather(world, physics.shapes(), &filter, &bounds);
    // A ragdoll is cosmetic: what a server never spawns, a predicting
    // client's character must not walk into (stage 177a).
    crate::ragdoll::leave_out_parts(world, &mut candidates);
    let mover = Mover {
        world,
        candidates: &candidates,
        shape: geometry,
        offset: collider.offset,
        up,
        floor_cos: fanalor_scene::floor_angle::floor_cos(body.floor_max_angle),
    };
    let (mut slide, pushes) = mover.slide(&body, &mut at, velocity, delta);
    if body.contact.on_floor
        && !slide.contact.on_floor
        && body.snap > 0.0
        && slide.velocity.dot(up) <= 0.0
    {
        mover.snap(&mut at, &mut slide, body.snap);
    }
    drop(mover);
    // Once the move is over and the world is free to write: the bodies it
    // walked into, shoved for the step that follows to move.
    push::apply(
        world,
        physics,
        &pushes,
        body.push_force,
        delta,
        &mut slide.velocity,
    );

    slide.contact.floor_pose = slide
        .contact
        .floor
        .and_then(|floor| usable::composed_pose(world, floor).ok())
        .map(|floor| (floor.translation, floor.rotation));
    slide.contact.platform_velocity = if delta > 0.0 {
        carried / delta
    } else {
        Vec3::ZERO
    };

    if let Some(transform) = world.get_mut::<Transform3D>(entity) {
        transform.translation = at.translation;
        transform.rotation = at.rotation;
    }
    if let Some(body) = world.get_mut::<CharacterBody3D>(entity) {
        body.contact = slide.contact;
    }
    Some(slide)
}

/// `value` if it is a finite length, else none.
fn finite_or_zero(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}
