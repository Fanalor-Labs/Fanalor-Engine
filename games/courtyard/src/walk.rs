//! Moving the player one tick: over the ground towards what it was asked,
//! falling under gravity, sliding along walls and pushing crates — unless
//! a tag has stunned it — and counting down its stun and its reload.

use fanalor_core::physics3d::{character, PhysicsWorld3D};
use fanalor_core::replication::Pass;
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Vec2, Vec3};
use fanalor_scene::CharacterBody3D;

use crate::{Player, Steer, TAG_COOLDOWN};

/// Moves `player` one tick of `delta` seconds as `steer` asks: its velocity
/// over the ground closes on the walk or run speed in that direction at the
/// player's acceleration, gravity adds to the rest, and
/// `move_and_slide` carries it among `physics`' colliders — stopping at
/// walls and shoving what its `CharacterBody3D::push_force` can move.
///
/// While [`Player::stunned`] lasts it asks for no speed (it still falls
/// and is slid); the stun and [`Player::reload`] count down by `delta`, and
/// a tag the player may fire ([`Player::can_tag`]) starts the reload — the
/// server tests the tag itself (`tag.rs`) before this runs.
///
/// The one function a tick moves the player with, wherever it runs:
/// alone, on the server, and in its client's prediction alike, which is
/// why everything it reads is the player's own replicated state, the
/// input and the step. On a [`Pass::Replay`] — a client replaying inputs
/// on top of a correction — it pushes nothing: the bodies the first pass
/// pushed are not rewound with the player, so a replay of N inputs would
/// push them N more times.
///
/// Answers the velocity it kept on the player ([`Player::velocity`]):
/// over the ground what it asked for, which its animation shows (and its
/// clips' footfalls sound) while the slide ends on a floor
/// ([`Player::grounded`]), and the fall the slide left — or `None`, moving
/// nothing, for an entity that is not a player with a character body.
pub fn walk(
    world: &mut World,
    physics: &PhysicsWorld3D,
    player: Entity,
    steer: &Steer,
    gravity: Vec3,
    delta: f32,
    pass: Pass,
) -> Option<Vec3> {
    let tuning = *world.get::<Player>(player)?;
    let body = world.get::<CharacterBody3D>(player)?;
    let on_floor = body.is_on_floor();
    let push_force = body.push_force;
    let delta = if delta.is_finite() {
        delta.max(0.0)
    } else {
        0.0
    };
    let speed = if steer.run {
        tuning.run_speed
    } else {
        tuning.walk_speed
    };
    let stunned = tuning.stunned > 0.0;
    let want = if stunned {
        Vec2::ZERO
    } else {
        steer.direction() * speed
    };
    let have = Vec2::new(tuning.velocity.x, tuning.velocity.z);
    let ground = approach(have, want, tuning.acceleration * delta);
    // On a floor the fall is spent; off one it keeps growing.
    let fall = if on_floor {
        gravity.y * delta
    } else {
        tuning.velocity.y + gravity.y * delta
    };
    let velocity = Vec3::new(ground.x, fall, ground.y);
    // A replay moves the player alone: its push is put back after.
    if pass.is_replay() {
        if let Some(body) = world.get_mut::<CharacterBody3D>(player) {
            body.push_force = 0.0;
        }
    }
    let slide = character::move_and_slide(world, physics, player, velocity, delta);
    if pass.is_replay() {
        if let Some(body) = world.get_mut::<CharacterBody3D>(player) {
            body.push_force = push_force;
        }
    }
    let slide = slide?;
    let kept = if slide.velocity.is_finite() {
        slide.velocity
    } else {
        Vec3::ZERO
    };
    // Over the ground the player keeps what it asked for, not what the
    // walls left of it: leaning on a door keeps pushing at walking speed,
    // where the slide's remainder would start each tick from nothing and
    // push at one tick's acceleration. The fall is the slide's: a landing
    // ends it.
    let velocity = Vec3::new(ground.x, kept.y, ground.y);
    let grounded = world
        .get::<CharacterBody3D>(player)
        .is_some_and(CharacterBody3D::is_on_floor);
    if let Some(player) = world.get_mut::<Player>(player) {
        player.velocity = velocity;
        player.grounded = grounded;
        player.stunned = (tuning.stunned - delta).max(0.0);
        player.reload = if steer.tag.is_some() && tuning.can_tag() {
            TAG_COOLDOWN
        } else {
            (tuning.reload - delta).max(0.0)
        };
    }
    Some(velocity)
}

/// `from` moved towards `to` by at most `step`. A step below zero is no
/// step (never away from `to`); one that is not finite arrives.
fn approach(from: Vec2, to: Vec2, step: f32) -> Vec2 {
    if !step.is_finite() {
        return to;
    }
    let step = step.max(0.0);
    let gap = to - from;
    if gap.length() <= step {
        return to;
    }
    match gap.try_normalize() {
        Some(towards) => from + towards * step,
        // A gap too small to have a direction is no gap.
        None => to,
    }
}

#[cfg(test)]
mod tests;
