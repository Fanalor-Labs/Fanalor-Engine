//! What counts as touching for collision events: a solid pair that
//! overlaps, or is apart by no more than `SolverParams::touching_distance`
//! (Box2D v3's speculative points); a sensor pair only while it overlaps.

mod common;

use common::*;
use fanalor_ecs::{Entity, World};
use fanalor_physics2d::{PhysicsWorld2D, Touch};
use fanalor_render::glam::Vec2;
use fanalor_scene::{OneWay, RigidBody2D, Sensor};

/// A floor whose top is at y = 0, and a weightless dynamic box of half
/// extent 0.2 whose bottom is `gap` above it.
fn box_above_the_floor(gap: f32) -> (World, Entity, Entity) {
    let mut world = World::new();
    let floor = spawn_box(&mut world, Vec2::new(0.0, -0.1), Vec2::new(2.0, 0.1), None);
    let body = spawn_box(
        &mut world,
        Vec2::new(0.0, 0.2 + gap),
        Vec2::splat(0.2),
        Some(1.0),
    );
    world
        .get_mut::<RigidBody2D>(body)
        .expect("a body")
        .gravity_scale = 0.0;
    (world, floor, body)
}

/// Every event of `count` weightless steps, as (touch, sensor).
fn events(world: &mut World, physics: &mut PhysicsWorld2D, count: usize) -> Vec<(Touch, bool)> {
    let mut seen = Vec::new();
    for _ in 0..count {
        physics.step_once(world, Vec2::ZERO);
        seen.extend(physics.events().iter().map(|e| (e.touch, e.sensor)));
    }
    seen
}

#[test]
fn a_body_a_hair_above_the_floor_touches_it_and_one_further_does_not() {
    let (mut world, _, _) = box_above_the_floor(0.01);
    let mut physics = PhysicsWorld2D::new();
    assert_eq!(
        events(&mut world, &mut physics, 10),
        [(Touch::Began, false)]
    );
    assert!(physics.contacts().is_empty(), "touching, nothing to solve");

    let (mut world, _, _) = box_above_the_floor(0.05);
    assert_eq!(events(&mut world, &mut PhysicsWorld2D::new(), 10), []);
}

#[test]
fn a_touching_distance_of_zero_is_overlap_only() {
    let (mut world, _, _) = box_above_the_floor(0.01);
    let mut physics = PhysicsWorld2D::new();
    physics.params_mut().touching_distance = 0.0;
    assert_eq!(events(&mut world, &mut physics, 10), []);
}

#[test]
fn moving_off_past_the_distance_ends_the_pair() {
    let (mut world, _, body) = box_above_the_floor(0.01);
    let mut physics = PhysicsWorld2D::new();
    assert_eq!(events(&mut world, &mut physics, 1), [(Touch::Began, false)]);
    world.get_mut::<RigidBody2D>(body).expect("a body").velocity = Vec2::new(0.0, 1.0);
    assert_eq!(events(&mut world, &mut physics, 5), [(Touch::Ended, false)]);
}

#[test]
fn a_sensor_a_hair_away_touches_nothing() {
    let (mut world, floor, _) = box_above_the_floor(0.01);
    world.insert(floor, Sensor);
    assert_eq!(events(&mut world, &mut PhysicsWorld2D::new(), 10), []);
}

#[test]
fn a_one_way_platform_a_hair_above_a_body_is_not_touched_from_below() {
    // The box's top a hair under a platform that lets things up through it.
    let mut world = World::new();
    let platform = spawn_box(&mut world, Vec2::new(0.0, 0.1), Vec2::new(2.0, 0.1), None);
    world.insert(platform, OneWay::default());
    let body = spawn_box(
        &mut world,
        Vec2::new(0.0, -0.21),
        Vec2::splat(0.2),
        Some(1.0),
    );
    world
        .get_mut::<RigidBody2D>(body)
        .expect("a body")
        .gravity_scale = 0.0;
    assert_eq!(events(&mut world, &mut PhysicsWorld2D::new(), 10), []);

    // The same gap from above is standing on it.
    let (mut world, floor, _) = box_above_the_floor(0.01);
    world.insert(floor, OneWay::default());
    assert_eq!(
        events(&mut world, &mut PhysicsWorld2D::new(), 10),
        [(Touch::Began, false)]
    );
}

#[test]
fn a_floor_moved_from_under_a_sleeping_body_a_hair_above_it_ends_the_pair() {
    // The pair is near, not overlapping, so it is no support of the body's
    // and moving the floor wakes nothing: the kept pair must still notice.
    let (mut world, floor, _) = box_above_the_floor(0.01);
    let mut physics = PhysicsWorld2D::new();
    assert_eq!(
        events(&mut world, &mut physics, 120),
        [(Touch::Began, false)]
    );
    assert_eq!(physics.asleep_count(), 1, "the body has gone to sleep");

    // Slid until its corner is 0.018 right of the body's and still 0.01
    // below: apart by 0.0206 diagonally, past the distance, while the
    // bounds stay close enough to keep the pair a candidate.
    world
        .get_mut::<fanalor_scene::Transform2D>(floor)
        .expect("a floor")
        .translation
        .x += 2.218;
    assert_eq!(events(&mut world, &mut physics, 1), [(Touch::Ended, false)]);
}
