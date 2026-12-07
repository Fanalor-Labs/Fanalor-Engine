//! The walk's speed, its steps and what it leaves alone; a replay that pushes nothing; a stun and a tag's reload.

use fanalor_scene::{BodyType, Collider3D, ColliderShape3D, RigidBody3D, Transform3D};

use super::*;
use crate::Tag;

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
    let still = Steer::default();
    for _ in 0..3 {
        let kept = walk(
            &mut world,
            &physics,
            player,
            &still,
            Vec3::ZERO,
            0.1,
            Pass::First,
        );
        assert!(kept.is_some(), "a player with a body moves");
    }
    let velocity = world.get::<Player>(player).expect("kept").velocity;
    assert!(velocity.is_finite(), "{velocity}");
}

/// A floor, a 20 kg crate 1.5 m along +X and a player with a push
/// force between them, its shapes built by a step.
fn crate_ahead() -> (World, PhysicsWorld3D, Entity, Entity) {
    let mut world = World::new();
    let floor = world.spawn();
    world.insert(
        floor,
        Transform3D::from_translation(Vec3::new(0.0, -0.5, 0.0)),
    );
    world.insert(floor, Collider3D::cuboid(Vec3::new(20.0, 0.5, 20.0)));
    let crate_ = world.spawn();
    world.insert(
        crate_,
        Transform3D::from_translation(Vec3::new(1.5, 0.5, 0.0)),
    );
    world.insert(crate_, Collider3D::cuboid(Vec3::splat(0.5)));
    world.insert(crate_, RigidBody3D::new_dynamic(20.0));
    let player = world.spawn();
    world.insert(
        player,
        Transform3D::from_translation(Vec3::new(0.65, 0.91, 0.0)),
    );
    world.insert(
        player,
        Collider3D::new(ColliderShape3D::Capsule {
            half_height: 0.9,
            radius: 0.3,
        }),
    );
    world.insert(
        player,
        CharacterBody3D {
            push_force: 400.0,
            ..CharacterBody3D::default()
        },
    );
    world.insert(
        player,
        Player {
            velocity: Vec3::new(2.0, 0.0, 0.0),
            ..Player::default()
        },
    );
    let mut physics = PhysicsWorld3D::default();
    physics.step_once(
        &mut world,
        &fanalor_assets::Meshes::default(),
        Vec3::ZERO,
        1.0 / 60.0,
    );
    (world, physics, player, crate_)
}

fn crate_speed(world: &World, crate_: Entity) -> f32 {
    world
        .get::<RigidBody3D>(crate_)
        .expect("a body")
        .velocity
        .length()
}

#[test]
fn a_replay_pushes_nothing_and_keeps_the_push_force() {
    let forward = Steer::over_ground(Vec2::X, false);
    let tick = 1.0 / 60.0;
    // Replayed against the crate five times over: it is not touched.
    let (mut world, physics, player, crate_) = crate_ahead();
    for _ in 0..5 {
        walk(
            &mut world,
            &physics,
            player,
            &forward,
            Vec3::ZERO,
            tick,
            Pass::Replay,
        )
        .expect("a player");
    }
    assert_eq!(crate_speed(&world, crate_), 0.0, "a replay pushed");
    let body = world.get::<CharacterBody3D>(player).expect("a body");
    assert_eq!(body.push_force, 400.0, "the push force is put back");
    assert_eq!(
        world.get::<RigidBody3D>(crate_).expect("a body").body_type,
        BodyType::Dynamic
    );
    // The same steps as the first pass push it.
    let (mut world, physics, player, crate_) = crate_ahead();
    for _ in 0..5 {
        walk(
            &mut world,
            &physics,
            player,
            &forward,
            Vec3::ZERO,
            tick,
            Pass::First,
        )
        .expect("a player");
    }
    assert!(crate_speed(&world, crate_) > 0.0, "the first pass pushes");
}

#[test]
fn a_stunned_player_stands_and_a_tag_starts_the_reload() {
    let (mut world, physics, player, _) = crate_ahead();
    let tick = 0.1;
    if let Some(p) = world.get_mut::<Player>(player) {
        p.stunned = 0.25;
        p.velocity = Vec3::ZERO;
    }
    let tagging = Steer::over_ground(Vec2::NEG_X, false).tagging(Tag::along(Vec3::X, 1));
    let from = world
        .get::<Transform3D>(player)
        .expect("placed")
        .translation;
    walk(
        &mut world,
        &physics,
        player,
        &tagging,
        Vec3::ZERO,
        tick,
        Pass::First,
    );
    let p = *world.get::<Player>(player).expect("a player");
    let to = world
        .get::<Transform3D>(player)
        .expect("placed")
        .translation;
    assert!(
        (to - from).length() < 1e-4,
        "stunned, it moved {from} to {to}"
    );
    assert!((p.stunned - 0.15).abs() < 1e-6, "{p:?}");
    assert_eq!(p.reload, 0.0, "a stunned player's tag is not taken");
    // The stun over, the tag starts the reload, which then counts down.
    for _ in 0..2 {
        walk(
            &mut world,
            &physics,
            player,
            &Steer::default(),
            Vec3::ZERO,
            tick,
            Pass::First,
        );
    }
    assert!(world.get::<Player>(player).expect("a player").can_tag());
    walk(
        &mut world,
        &physics,
        player,
        &tagging,
        Vec3::ZERO,
        tick,
        Pass::First,
    );
    assert_eq!(
        world.get::<Player>(player).expect("a player").reload,
        TAG_COOLDOWN
    );
    walk(
        &mut world,
        &physics,
        player,
        &tagging,
        Vec3::ZERO,
        tick,
        Pass::First,
    );
    let p = *world.get::<Player>(player).expect("a player");
    assert!((p.reload - (TAG_COOLDOWN - tick)).abs() < 1e-6, "{p:?}");
}

#[test]
fn something_that_is_not_a_player_does_not_move() {
    let mut world = World::new();
    let thing = world.spawn();
    let physics = PhysicsWorld3D::default();
    let steer = Steer::over_ground(Vec2::X, false);
    assert_eq!(
        walk(
            &mut world,
            &physics,
            thing,
            &steer,
            Vec3::ZERO,
            0.1,
            Pass::First
        ),
        None
    );
}
