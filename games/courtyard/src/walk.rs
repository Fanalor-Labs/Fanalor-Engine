//! Moving the player one tick: over the ground towards what it was asked,
//! falling under gravity, sliding along walls and pushing crates.

use fanalor_core::physics3d::{character, PhysicsWorld3D};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Vec2, Vec3};
use fanalor_scene::CharacterBody3D;

use crate::{Player, Steer};

/// Moves `player` one tick of `delta` seconds as `steer` asks: its velocity
/// over the ground closes on the walk or run speed in that direction at the
/// player's acceleration, gravity adds to the rest, and
/// `move_and_slide` carries it among `physics`' colliders — stopping at
/// walls and shoving what its `CharacterBody3D::push_force` can move.
///
/// The one function a tick moves the player with, wherever it runs:
/// alone, and on stage 161's server and in its client's prediction alike.
/// Answers the velocity it kept on the player ([`Player::velocity`]):
/// over the ground what it asked for, which its animation shows and its
/// footsteps follow, and the fall the slide left — or `None`, moving
/// nothing, for an entity that is not a player with a character body.
pub fn walk(
    world: &mut World,
    physics: &PhysicsWorld3D,
    player: Entity,
    steer: Steer,
    gravity: Vec3,
    delta: f32,
) -> Option<Vec3> {
    let tuning = *world.get::<Player>(player)?;
    let on_floor = world.get::<CharacterBody3D>(player)?.is_on_floor();
    let speed = if steer.run {
        tuning.run_speed
    } else {
        tuning.walk_speed
    };
    let want = steer.direction.clamp_length_max(1.0) * speed;
    let have = Vec2::new(tuning.velocity.x, tuning.velocity.z);
    let ground = approach(have, want, tuning.acceleration * delta);
    // On a floor the fall is spent; off one it keeps growing.
    let fall = if on_floor {
        gravity.y * delta
    } else {
        tuning.velocity.y + gravity.y * delta
    };
    let velocity = Vec3::new(ground.x, fall, ground.y);
    let slide = character::move_and_slide(world, physics, player, velocity, delta)?;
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
    if let Some(player) = world.get_mut::<Player>(player) {
        player.velocity = velocity;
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
