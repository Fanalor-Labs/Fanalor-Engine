//! A character's contact re-derived where it stands: a move of nothing.
//!
//! The next [`move_and_slide`](super::move_and_slide) reads the last one's
//! contact — whether it may snap, which floor carries it and from what
//! pose. A character put somewhere by something other than its own move —
//! a prediction rolled back to the server's state, a teleport — still
//! holds the contact of where it was. [`refresh_contact`] makes it the
//! contact of where it is: a floor within the skin below it is stood on,
//! from the pose that floor has now, and nothing else is touched (a move
//! of nothing slides along no wall). Godot's `apply_floor_snap` asks the
//! same of a body, without moving it.

use fanalor_ecs::{Entity, World};
use fanalor_scene::{
    CharacterBody2D, CharacterContact2D, Collider2D, CollisionLayers, Transform2D,
};

use super::slide::Mover;
use super::{inflated, Slide2D, TOUCH};
use crate::query2d::QueryFilter;

/// The least the cast starts above where the character stands, in world
/// units: clear of the touch band, where a normal a rounding off the
/// surface decides whether a cast meets it.
const SETTLE: f32 = 1e-3;

/// Re-derives the contact of the character `entity` at its pose, without
/// moving it, and stores it on its [`CharacterBody2D`]: on a floor when a
/// floor's surface is within its skin below it, or it overlaps one, with
/// that floor's pose now; otherwise touching nothing.
///
/// `None`, changing nothing, unless the entity has a [`CharacterBody2D`],
/// a [`Collider2D`] and a [`Transform2D`].
pub fn refresh_contact(world: &mut World, entity: Entity) -> Option<CharacterContact2D> {
    let body = world.get::<CharacterBody2D>(entity)?.clone();
    let collider = *world.get::<Collider2D>(entity)?;
    let transform = *world.get::<Transform2D>(entity)?;
    let mask = world
        .get::<CollisionLayers>(entity)
        .map_or(CollisionLayers::ALL, |l| l.mask);
    let skin = if body.skin.is_finite() {
        body.skin.max(0.0)
    } else {
        0.0
    };
    let (shape, at) = inflated(&collider, &transform, skin);
    let mover = Mover {
        world,
        shape,
        filter: QueryFilter::new().looking_at(mask).excluding(entity),
        up: body.up_direction(),
        floor_cos: fanalor_scene::floor_angle::floor_cos(body.floor_max_angle),
    };
    // The grown shape rests touching what it stands on, where a cast's
    // touch is decided by a normal measured a rounding from the surface:
    // cast from a skin above, so the floor is met moving in, down to a
    // skin below — a character a rounding above its floor still stands
    // on it.
    let reach = skin.max(SETTLE) + TOUCH;
    let lifted = Transform2D {
        translation: at.translation + mover.up * reach,
        ..at
    };
    let mut slide = Slide2D::default();
    // Only a floor is looked for: anything else in the skin — a crate
    // pressed against the side, a wall, a ceiling the lift reaches — is
    // overlapped at once, and kept would hide the floor behind it. An
    // overlap of a floor counts: a move that ended a rounding inside its
    // floor still stood on it, and its next move pushes out of it.
    if let Some(hit) = mover.cast_floor(&lifted, -mover.up * (2.0 * reach)) {
        mover.touch(&mut slide, hit);
    }
    let mut contact = slide.contact;
    contact.floor_pose = contact
        .floor
        .and_then(|floor| world.get::<Transform2D>(floor))
        .map(|floor| (floor.translation, floor.rotation));
    if let Some(body) = world.get_mut::<CharacterBody2D>(entity) {
        body.contact = contact;
    }
    Some(contact)
}
