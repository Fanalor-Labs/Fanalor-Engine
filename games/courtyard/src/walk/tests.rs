//! The walk's speed, its steps and what it leaves alone.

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
