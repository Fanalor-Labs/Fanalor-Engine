//! What counts as touching for collision events: a solid pair that
//! overlaps, or is apart by no more than `SolverParams::touching_distance`
//! (Box2D v3's speculative points); a sensor pair only while it overlaps.

mod common;

use common::*;
use fanalor_ecs::{Entity, World};
use fanalor_physics2d::{PhysicsWorld2D, Touch};
use fanalor_render::glam::Vec2;
use fanalor_scene::{Collider2D, OneWay, PhysicsMaterial, RigidBody2D, Sensor, Transform2D};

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

/// Breakout's ball and a brick: a 0.2 bouncy circle at 7 to 10 units a
/// second — fast at 60 Hz, so stopped ahead of the solve — from below
/// into a static box, at offsets that leave the step's end a different
/// rounding error from its face each time. Every bounce off the box is a
/// `Began` for the pair, then an `Ended` once apart.
#[test]
fn a_fast_bounce_off_a_face_it_never_overlaps_still_began() {
    use fanalor_physics2d::Touch;

    let bouncy = PhysicsMaterial {
        friction: 0.0,
        restitution: 1.0,
    };
    let mut silent = Vec::new();
    for speed in [7.0, 8.5, 10.0] {
        for start in 0..40 {
            let mut world = World::new();
            let brick = spawn_box(&mut world, Vec2::new(0.0, 1.4), Vec2::new(0.8, 0.22), None);
            world.insert(brick, bouncy);
            let ball = shot(
                &mut world,
                Collider2D::Circle { radius: 0.2 },
                Vec2::new(0.0, speed),
            );
            world.insert(ball, bouncy);
            world
                .get_mut::<Transform2D>(ball)
                .expect("placed")
                .translation
                .y = start as f32 * 0.0137;
            world.get_mut::<RigidBody2D>(ball).expect("a body").bullet = true;
            let mut physics = PhysicsWorld2D::new();
            let (mut began, mut ended) = (0, 0);
            for _ in 0..60 {
                physics.step_once(&mut world, Vec2::ZERO);
                for event in physics.events() {
                    assert_eq!(event.other(ball), Some(brick));
                    match event.touch {
                        Touch::Began => began += 1,
                        Touch::Ended => ended += 1,
                    }
                }
            }
            assert!(velocity(&world, ball).y < 0.0, "it bounced back");
            if (began, ended) != (1, 1) {
                silent.push((speed, start, began, ended));
            }
        }
    }
    assert!(
        silent.is_empty(),
        "(speed, start, began, ended): {silent:?}"
    );
}

#[test]
fn a_fast_landing_that_does_not_bounce_begins_once_and_never_ends() {
    use fanalor_physics2d::Touch;

    let dead = PhysicsMaterial {
        friction: 0.6,
        restitution: 0.0,
    };
    let bodies = [
        ("circle", Collider2D::Circle { radius: 0.1 }),
        (
            "box",
            Collider2D::Box {
                half_extents: Vec2::splat(0.1),
            },
        ),
    ];
    let mut flapped = Vec::new();
    for (name, collider) in &bodies {
        for speed in [8.0, 15.0, 30.0] {
            for start in 0..20 {
                let mut world = World::new();
                let floor = spawn_box(
                    &mut world,
                    Vec2::new(0.0, -0.05),
                    Vec2::new(5.0, 0.05),
                    None,
                );
                world.insert(floor, dead);
                let body = shot(&mut world, *collider, Vec2::new(0.0, -speed));
                world.insert(body, dead);
                world
                    .get_mut::<Transform2D>(body)
                    .expect("placed")
                    .translation = Vec2::new(0.0, 2.0 + start as f32 * 0.0137);
                world
                    .get_mut::<RigidBody2D>(body)
                    .expect("a body")
                    .gravity_scale = 1.0;
                let mut physics = PhysicsWorld2D::new();
                let mut touches = Vec::new();
                for _ in 0..120 {
                    physics.step_once(&mut world, G);
                    touches.extend(physics.events().iter().map(|event| event.touch));
                }
                let landed = (translation(&world, body).y - 0.1).abs() < 0.03;
                if !landed || touches != [Touch::Began] {
                    flapped.push((*name, speed, start, touches));
                }
            }
        }
    }
    assert!(
        flapped.is_empty(),
        "(body, speed, start, events): {flapped:?}"
    );
}

/// A static box of half extent 0.5 at the origin, and a weightless circle
/// of radius 0.2 off its top-right corner, `gap` from it diagonally: the
/// bounds overlap whatever the gap, so the pair is a candidate and only
/// the distance decides.
fn circle_off_a_corner(gap: f32) -> (World, Entity, Entity) {
    let mut world = World::new();
    let block = spawn_box(&mut world, Vec2::ZERO, Vec2::splat(0.5), None);
    let along = Vec2::splat(std::f32::consts::FRAC_1_SQRT_2) * (0.2 + gap);
    let ball = shot(&mut world, Collider2D::Circle { radius: 0.2 }, Vec2::ZERO);
    world
        .get_mut::<Transform2D>(ball)
        .expect("placed")
        .translation = Vec2::splat(0.5) + along;
    (world, block, ball)
}

/// [`circle_off_a_corner`] 0.015 away, stepped until the circle sleeps
/// touching the box.
fn asleep_a_hair_off_a_corner() -> (World, PhysicsWorld2D, Entity, Entity) {
    let (mut world, block, ball) = circle_off_a_corner(0.015);
    let mut physics = PhysicsWorld2D::new();
    assert_eq!(
        events(&mut world, &mut physics, 60),
        [(Touch::Began, false)]
    );
    assert!(physics.is_asleep(ball), "the circle has gone to sleep");
    (world, physics, block, ball)
}

#[test]
fn a_touching_distance_lowered_under_a_pair_ends_it_asleep_or_awake() {
    let (mut world, block, _) = circle_off_a_corner(0.015);
    let mut physics = PhysicsWorld2D::new();
    physics.params_mut().sleep.enabled = false;
    events(&mut world, &mut physics, 60);
    physics.params_mut().touching_distance = 0.01;
    assert_eq!(events(&mut world, &mut physics, 2), [(Touch::Ended, false)]);

    let (mut world, mut physics, _, _) = asleep_a_hair_off_a_corner();
    physics.params_mut().touching_distance = 0.01;
    assert_eq!(events(&mut world, &mut physics, 2), [(Touch::Ended, false)]);
    let _ = block;
}

#[test]
fn a_sleeping_body_shrunk_away_from_a_near_pair_ends_it() {
    let (mut world, mut physics, _, ball) = asleep_a_hair_off_a_corner();
    *world.get_mut::<Collider2D>(ball).expect("a collider") = Collider2D::Circle { radius: 0.19 };
    assert_eq!(events(&mut world, &mut physics, 2), [(Touch::Ended, false)]);
}

#[test]
fn a_static_side_resized_away_from_a_sleeping_near_pair_ends_it() {
    let (mut world, mut physics, block, _) = asleep_a_hair_off_a_corner();
    *world.get_mut::<Collider2D>(block).expect("a collider") = Collider2D::Box {
        half_extents: Vec2::splat(0.49),
    };
    assert_eq!(events(&mut world, &mut physics, 2), [(Touch::Ended, false)]);
}

#[test]
fn a_sleeping_body_shrunk_off_its_floor_wakes_and_lets_go() {
    // The overlap cache's side of the same hole: the contact a sleeping
    // ball rested with is not its contact once it is smaller.
    let (mut world, floor, ball) = floor_and_ball();
    let mut physics = PhysicsWorld2D::new();
    for _ in 0..200 {
        physics.step_once(&mut world, G);
    }
    assert!(physics.is_asleep(ball), "the ball has gone to sleep");
    *world.get_mut::<Collider2D>(ball).expect("a collider") = Collider2D::Circle { radius: 0.4 };
    physics.step_once(&mut world, G);
    assert!(!physics.is_asleep(ball), "a new shape wakes the body");
    assert!(
        physics.contacts().is_empty(),
        "0.1 above the floor: {:?}",
        physics.contacts()
    );
    assert!(
        physics
            .events()
            .iter()
            .any(|e| e.touch == Touch::Ended && e.other(ball) == Some(floor)),
        "{:?}",
        physics.events()
    );
}

#[test]
fn a_near_pair_woken_in_the_step_that_found_it_is_measured_again() {
    // Sleeping at once, a box rests 0.0002 above the floor; a second box
    // lands on it, wakes it in the step whose collide reused its near
    // pair, and pushes it into the floor. That overlap must be found and
    // solved, not passed over as the cached near pair.
    let mut world = World::new();
    let floor = spawn_box(&mut world, Vec2::new(0.0, -0.1), Vec2::new(2.0, 0.1), None);
    let below = spawn_box(
        &mut world,
        Vec2::new(0.0, 0.2002),
        Vec2::splat(0.2),
        Some(1.0),
    );
    world
        .get_mut::<RigidBody2D>(below)
        .expect("a body")
        .gravity_scale = 0.0;
    let mut physics = PhysicsWorld2D::new();
    physics.params_mut().sleep.time_to_sleep = 0.0;
    assert_eq!(events(&mut world, &mut physics, 3), [(Touch::Began, false)]);
    assert!(physics.is_asleep(below));

    let above = spawn_box(
        &mut world,
        Vec2::new(0.0, 0.5902),
        Vec2::splat(0.2),
        Some(1.0),
    );
    world
        .get_mut::<RigidBody2D>(above)
        .expect("a body")
        .gravity_scale = 0.0;
    // A step's contacts are the overlaps at its start, so a box left in
    // the floor by one step is owed a contact by the next.
    let mut sunk = Vec::new();
    let mut was_in = None;
    for step in 0..6 {
        physics.step_once(&mut world, Vec2::ZERO);
        let solved = physics
            .contacts()
            .iter()
            .any(|c| (c.a, c.b) == (below, floor) || (c.a, c.b) == (floor, below));
        if let Some(bottom) = was_in.filter(|_| !solved) {
            sunk.push((step, bottom));
        }
        let bottom = translation(&world, below).y - 0.2;
        was_in = (bottom < -1e-4).then_some(bottom);
    }
    assert!(sunk.is_empty(), "in the floor with no contact: {sunk:?}");
}
