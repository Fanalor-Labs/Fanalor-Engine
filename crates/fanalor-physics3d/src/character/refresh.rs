//! A character's contact re-derived where it stands: a move of nothing.
//!
//! The next [`move_and_slide`](super::move_and_slide) reads the last one's
//! contact — whether it may snap, which floor carries it and from what
//! pose. A character put somewhere by something other than its own move —
//! a prediction rolled back to the server's state, a teleport — still
//! holds the contact of where it was. [`refresh_contact`] makes it the
//! contact of where it is: a floor (or a ledge's edge whose top is one)
//! within the skin below it is stood on, from the pose that floor has now,
//! and nothing else is touched — a move of nothing slides along no wall.
//! Godot's `apply_floor_snap` asks the same of a body, without moving it.
//! The 3D twin of `fanalor_physics2d::refresh_contact`.

use fanalor_ecs::{Entity, World};
use fanalor_scene::{
    CharacterBody3D, CharacterContact3D, Collider3D, CollisionLayers, Transform3D,
};
use parry3d::bounding_volume::BoundingVolume;

use super::inflated::inflated;
use super::slide::Mover;
use super::{finite_or_zero, Slide3D, TOUCH};
use crate::query3d::{self, QueryFilter};
use crate::{shape, usable, PhysicsWorld3D};

/// The least the cast starts above where the character stands, in metres:
/// clear of the touch band, where a normal a rounding off the surface
/// decides whether a cast meets it.
const SETTLE: f32 = 1e-3;

/// Re-derives the contact of the character `entity` at its pose, without
/// moving it, and stores it on its [`CharacterBody3D`]: on a floor when a
/// floor's surface is within its skin below it, or it overlaps one, with
/// that floor's pose now; otherwise touching nothing.
///
/// `None`, changing nothing, on the terms
/// [`move_and_slide`](super::move_and_slide) moves nothing on: no
/// [`CharacterBody3D`], no convex [`Collider3D`], or a transform the step
/// cannot simulate.
pub fn refresh_contact(
    world: &mut World,
    physics: &PhysicsWorld3D,
    entity: Entity,
) -> Option<CharacterContact3D> {
    let body = world.get::<CharacterBody3D>(entity)?.clone();
    let collider = world.get::<Collider3D>(entity)?.clone();
    let at = usable::world_pose(world, entity).ok()?;
    let skin = finite_or_zero(body.skin);
    let geometry = inflated(world, physics, entity, &collider, at.scale, skin).ok()?;
    let mask = world
        .get::<CollisionLayers>(entity)
        .map_or(CollisionLayers::ALL, |layers| layers.mask);
    let filter = QueryFilter::new().looking_at(mask).excluding(entity);
    let up = body.up_direction();
    // The grown shape rests touching what it stands on, where a cast's
    // touch is decided by a normal measured a rounding from the surface:
    // cast from a skin above, so the floor is met moving in, down to a
    // skin below — a character a rounding above its floor still stands
    // on it.
    let reach = skin.max(SETTLE) + TOUCH;
    let lifted = Transform3D {
        translation: at.translation + up * reach,
        ..at
    };
    let bounds = geometry
        .compute_aabb(&shape::pose(&at, collider.offset))
        .loosened(2.0 * reach + TOUCH);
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
    let mut slide = Slide3D::default();
    // Only a floor is looked for, piece by piece: anything else in the
    // skin — a crate pressed against the side, a wall, a ceiling the lift
    // reaches — is overlapped at once, and kept would hide the floor
    // behind it. An overlap of a floor counts: a move that ended a
    // rounding inside its floor still stood on it, and its next move
    // pushes out of it.
    let floor = mover
        .cast_where(&lifted, -up * (2.0 * reach), |hit| {
            mover.floor_under(hit).is_some()
        })
        .and_then(|hit| Some((hit, mover.floor_under(&hit)?)));
    if let Some((mut hit, floor)) = floor {
        hit.normal = floor.normal;
        mover.touch(&mut slide, hit);
    }
    drop(mover);
    let mut contact = slide.contact;
    contact.floor_pose = contact
        .floor
        .and_then(|floor| usable::composed_pose(world, floor).ok())
        .map(|floor| (floor.translation, floor.rotation));
    if let Some(body) = world.get_mut::<CharacterBody3D>(entity) {
        body.contact = contact;
    }
    Some(contact)
}
