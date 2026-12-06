//! The 3D world's events reaching a game: gathered over every step of a
//! frame, and the last body's despawn still ending what it touched; a
//! game moving a 3D character and asking the 3D world from its tick; a
//! broken 3D joint handed to each hook once.

use super::*;
use fanalor_ecs::Entity;
use fanalor_render::glam::Vec3;
use fanalor_scene::{Collider3D, RigidBody3D, Sensor, Touch, Transform3D};
use std::cell::RefCell;
use std::rc::Rc;

const FRAME: f32 = 1.0 / 60.0;

/// A static sensor box at the origin with a dynamic ball inside it, and no
/// gravity to move either.
fn app_with_a_trigger() -> (App, Entity, Entity) {
    let mut app = App {
        gravity_3d: Vec3::ZERO,
        ..Default::default()
    };
    let trigger = app.world.spawn();
    app.world.insert(trigger, Transform3D::default());
    app.world
        .insert(trigger, Collider3D::cuboid(Vec3::splat(1.0)));
    app.world.insert(trigger, Sensor);
    let ball = app.world.spawn();
    app.world.insert(ball, Transform3D::default());
    app.world.insert(ball, Collider3D::sphere(0.5));
    app.world.insert(ball, RigidBody3D::new_dynamic(1.0));
    (app, trigger, ball)
}

/// What each per-frame turn was handed, in order.
type Log = Rc<RefCell<Vec<Vec<Touch>>>>;

fn recording(app: App) -> (App, Log) {
    let seen: Log = Rc::new(RefCell::new(Vec::new()));
    let record = seen.clone();
    let app = app.with_simulation().with_update(move |tick| {
        record
            .borrow_mut()
            .push(tick.events_3d.iter().map(|event| event.touch).collect());
    });
    (app, seen)
}

#[test]
fn the_per_frame_tick_sees_every_3d_step_of_the_frame_once() {
    // A frame owing two steps: the ball begins inside the trigger on the
    // first and has left it by the second, at 100 m/s.
    let (mut app, trigger, ball) = app_with_a_trigger();
    app.world
        .get_mut::<RigidBody3D>(ball)
        .expect("a body")
        .velocity = Vec3::new(0.0, -100.0, 0.0);
    let (mut app, seen) = recording(app);

    // The per-frame turn runs before the frame's steps, so a frame's
    // events reach it on the next frame's turn, as 2D's do.
    app.advance(FRAME * 2.0);
    app.advance(FRAME * 0.1);
    app.advance(FRAME * 0.1);

    assert_eq!(
        *seen.borrow(),
        vec![vec![], vec![Touch::Began, Touch::Ended], vec![]],
        "nothing stepped yet, then both edges of the two steps, then spent"
    );
    assert!(!app.physics_world_3d.touching().contains(trigger, ball));
}

#[test]
fn the_last_body_despawned_still_ends_what_it_touched() {
    let (app, trigger, ball) = app_with_a_trigger();
    let (mut app, seen) = recording(app);
    app.advance(FRAME);
    assert!(app.physics_world_3d.touching().contains(trigger, ball));

    // No RigidBody3D is left: the world steps once more, for the pair.
    app.world.despawn(ball);
    app.advance(FRAME);
    app.advance(FRAME);
    app.advance(FRAME);

    assert_eq!(
        *seen.borrow(),
        vec![vec![], vec![Touch::Began], vec![Touch::Ended], vec![]],
        "began, then ended by the despawn, then nothing"
    );
    assert!(!app.physics_world_3d.needs_step(&app.world));
}

#[test]
fn a_fixed_tick_moves_a_3d_character_onto_a_floor_and_asks_the_world() {
    // Through the crate's re-exports, as a game names them.
    use crate::physics3d::move_and_slide;
    use crate::{query3d, QueryFilter};
    use fanalor_scene::{CharacterBody3D, ColliderShape3D};

    // `App::new`'s gravity; `Default` has none.
    let mut app = App {
        gravity_3d: Vec3::new(0.0, -9.81, 0.0),
        ..Default::default()
    };
    let floor = app.world.spawn();
    app.world.insert(
        floor,
        Transform3D::from_translation(Vec3::new(0.0, -0.5, 0.0)),
    );
    app.world
        .insert(floor, Collider3D::cuboid(Vec3::new(10.0, 0.5, 10.0)));
    let player = app.world.spawn();
    app.world.insert(
        player,
        Transform3D::from_translation(Vec3::new(0.0, 2.0, 0.0)),
    );
    app.world.insert(
        player,
        Collider3D::new(ColliderShape3D::Capsule {
            half_height: 0.9,
            radius: 0.3,
        }),
    );
    app.world.insert(player, CharacterBody3D::default());
    let below: Rc<RefCell<Option<f32>>> = Rc::new(RefCell::new(None));
    let seen = below.clone();
    let mut velocity = Vec3::ZERO;
    let mut app = app.with_simulation().with_fixed_update(move |tick| {
        velocity += tick.gravity_3d * tick.delta;
        if let Some(slide) =
            move_and_slide(tick.world, tick.physics_3d, player, velocity, tick.delta)
        {
            velocity = slide.velocity;
        }
        let ray = query3d::ray(
            tick.world,
            tick.physics_3d,
            Vec3::new(0.0, 5.0, 3.0),
            Vec3::NEG_Y,
            10.0,
            QueryFilter::new(),
        );
        *seen.borrow_mut() = ray.map(|hit| hit.distance);
    });
    for _ in 0..90 {
        app.advance(FRAME);
    }
    let body = app
        .world
        .get::<CharacterBody3D>(player)
        .expect("a character");
    assert!(body.is_on_floor());
    let feet = app
        .world
        .get::<Transform3D>(player)
        .expect("t")
        .translation
        .y
        - 0.9;
    assert!((feet - body.skin).abs() < 1e-3, "{feet}");
    assert_eq!(*below.borrow(), Some(5.0), "the floor's top, 5 m down");
}

#[test]
fn each_hook_is_handed_a_broken_3d_joint_once() {
    use fanalor_scene::Joint3D;

    // A ball hung from the world on a joint too weak for it: it breaks on
    // the first step.
    let mut app = App {
        gravity_3d: Vec3::new(0.0, -9.81, 0.0),
        ..Default::default()
    };
    let ball = app.world.spawn();
    app.world.insert(ball, Transform3D::default());
    app.world.insert(ball, Collider3D::sphere(0.5));
    app.world.insert(ball, RigidBody3D::new_dynamic(1.0));
    app.world.insert(
        ball,
        Joint3D {
            break_force: Some(0.5),
            ..Joint3D::default()
        },
    );
    let frame_seen: Rc<RefCell<Vec<usize>>> = Rc::default();
    let fixed_seen: Rc<RefCell<Vec<usize>>> = Rc::default();
    let named = Rc::new(std::cell::Cell::new(None));
    let (frame_record, fixed_record, name) =
        (frame_seen.clone(), fixed_seen.clone(), named.clone());
    let mut app = app
        .with_simulation()
        .with_update(move |tick| {
            frame_record.borrow_mut().push(tick.broken_joints_3d.len());
            if let Some(broken) = tick.broken_joints_3d.first() {
                name.set(Some(broken.entity));
            }
        })
        .with_fixed_update(move |tick| fixed_record.borrow_mut().push(tick.broken_joints_3d.len()));

    app.advance(FRAME);
    app.advance(FRAME);
    app.advance(FRAME);

    assert_eq!(*frame_seen.borrow(), vec![0, 1, 0], "the frame after");
    assert_eq!(*fixed_seen.borrow(), vec![0, 1, 0], "the step after");
    assert_eq!(named.get(), Some(ball));
    assert!(app.world.get::<Joint3D>(ball).is_none());
    assert!(
        app.broken_joints_3d().is_empty(),
        "the last step broke none"
    );
}
