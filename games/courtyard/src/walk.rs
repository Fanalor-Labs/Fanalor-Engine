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
mod tests {
    use fanalor_scene::{Collider3D, Transform3D};

    use super::*;

    #[test]
    fn the_speed_closes_on_what_was_asked_and_no_further() {
        let step = approach(Vec2::ZERO, Vec2::new(2.0, 0.0), 0.5);
        assert!((step - Vec2::new(0.5, 0.0)).length() < 1e-6);
        let there = approach(Vec2::new(1.9, 0.0), Vec2::new(2.0, 0.0), 0.5);
        assert_eq!(there, Vec2::new(2.0, 0.0));
        assert_eq!(approach(Vec2::ONE, Vec2::ZERO, f32::INFINITY), Vec2::ZERO);
    }

    #[test]
    fn a_negative_step_stays_put_and_never_makes_nan() {
        // There already: no zero vector is normalized.
        let here = Vec2::new(2.0, -1.0);
        assert_eq!(approach(here, here, -0.5), here);
        assert_eq!(approach(Vec2::ZERO, Vec2::ZERO, -1.0), Vec2::ZERO);
        // Not there: a negative step moves nowhere, not backwards.
        assert_eq!(approach(Vec2::ZERO, Vec2::X, -0.5), Vec2::ZERO);
        // A gap too small to normalize arrives.
        let tiny = Vec2::new(f32::MIN_POSITIVE, 0.0);
        assert!(approach(Vec2::ZERO, tiny, 0.0).is_finite());
    }

    #[test]
    fn a_tick_with_negative_acceleration_does_not_poison_the_velocity() {
        let mut world = World::new();
        let player = world.spawn();
        world.insert(
            player,
            Player {
                acceleration: -14.0,
                ..Player::default()
            },
        );
        world.insert(player, CharacterBody3D::default());
        world.insert(player, Transform3D::default());
        world.insert(player, Collider3D::sphere(0.3));
        let physics = PhysicsWorld3D::default();
        let still = Steer {
            direction: Vec2::ZERO,
            run: false,
        };
        for _ in 0..3 {
            let kept = walk(&mut world, &physics, player, still, Vec3::ZERO, 0.1);
            assert!(kept.is_some(), "a player with a body moves");
        }
        let velocity = world.get::<Player>(player).expect("kept").velocity;
        assert!(velocity.is_finite(), "{velocity}");
    }

    #[test]
    fn something_that_is_not_a_player_does_not_move() {
        let mut world = World::new();
        let thing = world.spawn();
        let physics = PhysicsWorld3D::default();
        let steer = Steer {
            direction: Vec2::X,
            run: false,
        };
        assert_eq!(
            walk(&mut world, &physics, thing, steer, Vec3::ZERO, 0.1),
            None
        );
    }
}
