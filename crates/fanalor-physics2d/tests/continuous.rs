//! Fast bodies stopped where they first meet something instead of passing
//! through it in one step: against walls always, against moving bodies
//! when they are bullets.

mod common;

use common::*;
use fanalor_ecs::{Entity, World};
use fanalor_physics2d::PhysicsWorld2D;
use fanalor_render::glam::Vec2;
use fanalor_scene::{
    Collider2D, CollisionLayers, ConvexPolygon, OneWay, PhysicsMaterial, RigidBody2D, Transform2D,
};

/// A static wall 0.1 thick, its left face at x = 5.
fn wall(world: &mut World) -> Entity {
    spawn_box(world, Vec2::new(5.05, 0.0), Vec2::new(0.05, 5.0), None)
}

fn shot(world: &mut World, collider: Collider2D, velocity: Vec2) -> Entity {
    let entity = world.spawn();
    world.insert(entity, Transform2D::default());
    world.insert(entity, collider);
    let mut body = RigidBody2D::new_dynamic(1.0);
    body.velocity = velocity;
    body.gravity_scale = 0.0;
    world.insert(entity, body);
    entity
}

fn steps(world: &mut World, physics: &mut PhysicsWorld2D, count: usize) {
    for _ in 0..count {
        physics.step_once(world, Vec2::ZERO);
    }
}

fn shapes() -> [(&'static str, Collider2D); 4] {
    [
        (
            "box",
            Collider2D::Box {
                half_extents: Vec2::splat(0.25),
            },
        ),
        ("circle", Collider2D::Circle { radius: 0.25 }),
        (
            "capsule",
            Collider2D::Capsule {
                half_height: 0.5,
                radius: 0.25,
            },
        ),
        (
            "polygon",
            Collider2D::Polygon {
                points: ConvexPolygon::new(&[
                    Vec2::new(0.25, 0.0),
                    Vec2::new(-0.25, 0.25),
                    Vec2::new(-0.25, -0.25),
                ])
                .expect("a triangle"),
                radius: 0.0,
            },
        ),
    ]
}

#[test]
fn nothing_at_200_units_a_second_passes_a_wall_a_tenth_thick() {
    for (name, shape) in shapes() {
        let mut world = World::new();
        wall(&mut world);
        let fast = shot(&mut world, shape, Vec2::new(200.0, 0.0));
        let mut physics = PhysicsWorld2D::new();

        for _ in 0..60 {
            physics.step_once(&mut world, Vec2::ZERO);
            let x = translation(&world, fast).x;
            assert!(x < 5.0, "{name} passed the wall: at {x}");
        }
        let v = velocity(&world, fast);
        assert!(v.x <= 1e-3, "{name} is no longer going into it: {v}");
    }
}

#[test]
fn without_continuous_collision_it_tunnels() {
    // What the sweep is for: one step carries the body from one side to the
    // other, and the step's single collide never sees an overlap.
    let mut world = World::new();
    wall(&mut world);
    let fast = shot(
        &mut world,
        Collider2D::Circle { radius: 0.25 },
        Vec2::new(200.0, 0.0),
    );
    let mut physics = PhysicsWorld2D::new();
    physics.params_mut().continuous = false;
    steps(&mut world, &mut physics, 60);

    assert!(
        translation(&world, fast).x > 5.1,
        "{}",
        translation(&world, fast)
    );
}

#[test]
fn a_fast_ball_bounces_off_a_thin_wall_as_a_slow_one_would() {
    let mut world = World::new();
    let barrier = wall(&mut world);
    let bouncy = PhysicsMaterial {
        friction: 0.0,
        restitution: 1.0,
    };
    world.insert(barrier, bouncy);
    let fast = shot(
        &mut world,
        Collider2D::Circle { radius: 0.25 },
        Vec2::new(200.0, 0.0),
    );
    world.insert(fast, bouncy);
    let mut physics = PhysicsWorld2D::new();
    steps(&mut world, &mut physics, 10);

    let v = velocity(&world, fast);
    assert!(v.x < -150.0, "it came back: {v}");
    assert!(translation(&world, fast).x < 5.0);
}

#[test]
fn a_fast_fall_lands_on_the_floor() {
    let mut world = World::new();
    spawn_box(
        &mut world,
        Vec2::new(0.0, -0.05),
        Vec2::new(5.0, 0.05),
        None,
    );
    let fast = shot(
        &mut world,
        Collider2D::Box {
            half_extents: Vec2::splat(0.25),
        },
        Vec2::new(0.0, -300.0),
    );
    world
        .get_mut::<Transform2D>(fast)
        .expect("placed")
        .translation = Vec2::new(0.0, 10.0);
    world
        .get_mut::<RigidBody2D>(fast)
        .expect("a body")
        .gravity_scale = 1.0;
    let mut physics = PhysicsWorld2D::new();
    for _ in 0..180 {
        physics.step_once(&mut world, G);
    }
    let y = translation(&world, fast).y;
    assert!((y - 0.25).abs() < 0.03, "resting on the floor: {y}");
}

#[test]
fn a_spinning_bar_does_not_sweep_through_a_wall() {
    let mut world = World::new();
    wall(&mut world);
    let bar = shot(
        &mut world,
        Collider2D::Box {
            half_extents: Vec2::new(5.5, 0.05),
        },
        Vec2::ZERO,
    );
    world.get_mut::<Transform2D>(bar).expect("placed").rotation = std::f32::consts::FRAC_PI_2;
    world
        .get_mut::<RigidBody2D>(bar)
        .expect("a body")
        .angular_velocity = -60.0;
    let mut physics = PhysicsWorld2D::new();

    for _ in 0..30 {
        physics.step_once(&mut world, Vec2::ZERO);
        let turn = rotation(&world, bar);
        let centre = translation(&world, bar);
        // The bar's ends, 5.5 either side of its centre: neither may be
        // past the wall's far face within its height.
        let reach = Vec2::from_angle(turn) * 5.5;
        for tip in [centre + reach, centre - reach] {
            assert!(
                !(tip.x > 5.1 && tip.y.abs() < 4.9),
                "an end went through the wall at turn {turn}: {tip}"
            );
        }
        // And it is not inside it either, beyond the depth a contact
        // resolves.
        for tip in [centre + reach, centre - reach] {
            assert!(
                !(tip.x > 5.02 && tip.y.abs() < 4.9),
                "{tip} sank into the wall"
            );
        }
    }
}

#[test]
fn a_bullet_stops_at_a_thin_moving_body_and_a_plain_body_does_not() {
    for bullet in [true, false] {
        let mut world = World::new();
        let plank = spawn_box(
            &mut world,
            Vec2::new(5.05, 0.0),
            Vec2::new(0.05, 1.0),
            Some(1.0),
        );
        world
            .get_mut::<RigidBody2D>(plank)
            .expect("a body")
            .gravity_scale = 0.0;
        let fast = shot(
            &mut world,
            Collider2D::Circle { radius: 0.1 },
            Vec2::new(200.0, 0.0),
        );
        world.get_mut::<RigidBody2D>(fast).expect("a body").bullet = bullet;
        let mut physics = PhysicsWorld2D::new();
        steps(&mut world, &mut physics, 10);

        let x = translation(&world, fast).x;
        if bullet {
            assert!(
                x < translation(&world, plank).x,
                "the bullet stayed behind the plank: {x}"
            );
            assert!(
                velocity(&world, plank).x > 1.0,
                "and pushed it: {}",
                velocity(&world, plank)
            );
        } else {
            // Box2D's default, kept: only static geometry stops a body that
            // is not a bullet, so a crowd of fast bodies stays cheap.
            assert!(x > 10.0, "a plain body passes a thin moving one: {x}");
        }
    }
}

#[test]
fn a_fast_body_falls_onto_a_one_way_platform_and_rises_through_it() {
    let mut world = World::new();
    let platform = spawn_box(
        &mut world,
        Vec2::new(0.0, -0.05),
        Vec2::new(3.0, 0.05),
        None,
    );
    world.insert(platform, OneWay::default());
    let falling = shot(
        &mut world,
        Collider2D::Circle { radius: 0.25 },
        Vec2::new(0.0, -300.0),
    );
    world
        .get_mut::<Transform2D>(falling)
        .expect("placed")
        .translation = Vec2::new(0.0, 8.0);
    let rising = shot(
        &mut world,
        Collider2D::Circle { radius: 0.25 },
        Vec2::new(0.0, 300.0),
    );
    world
        .get_mut::<Transform2D>(rising)
        .expect("placed")
        .translation = Vec2::new(2.0, -8.0);
    let mut physics = PhysicsWorld2D::new();
    steps(&mut world, &mut physics, 10);

    assert!(translation(&world, falling).y > 0.0, "caught from above");
    assert!(
        translation(&world, rising).y > 8.0,
        "let through from below"
    );
}

#[test]
fn a_wall_on_a_layer_the_body_does_not_see_is_passed() {
    let mut world = World::new();
    let barrier = wall(&mut world);
    world.insert(
        barrier,
        CollisionLayers {
            layers: CollisionLayers::bit(1),
            mask: CollisionLayers::ALL,
        },
    );
    let fast = shot(
        &mut world,
        Collider2D::Circle { radius: 0.25 },
        Vec2::new(200.0, 0.0),
    );
    world.insert(
        fast,
        CollisionLayers {
            layers: CollisionLayers::bit(0),
            mask: CollisionLayers::bit(0),
        },
    );
    let mut physics = PhysicsWorld2D::new();
    steps(&mut world, &mut physics, 10);

    assert!(translation(&world, fast).x > 10.0);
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
