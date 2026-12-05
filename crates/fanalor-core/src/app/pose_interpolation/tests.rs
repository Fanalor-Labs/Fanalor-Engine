//! Pose interpolation through the loop: a 60 Hz tick drawn at 144 Hz.

use super::*;
use std::cell::Cell;
use std::rc::Rc;

use fanalor_ecs::Entity;
use fanalor_render::glam::{Vec2, Vec3};
use fanalor_scene::hierarchy::set_parent;
use fanalor_scene::{
    CameraFollow2D, Collider2D, Collider3D, RigidBody2D, RigidBody3D, SceneId, Transform2D,
    Transform3D, WorldTransforms2D, WorldTransforms3D,
};

/// The engine's fixed tick.
const TICK: f32 = 1.0 / 60.0;
/// A display that is no multiple of it.
const FRAME: f32 = 1.0 / 144.0;
/// Units a second the bodies move at.
const SPEED: f32 = 6.0;

/// A simulating app with no gravity and a 2D ball moving right at
/// [`SPEED`], interpolating or not.
fn moving_ball(interpolate: bool) -> (App, Entity) {
    let mut app = App {
        gravity: Vec2::ZERO,
        gravity_3d: Vec3::ZERO,
        ..Default::default()
    }
    .with_simulation();
    app.set_physics_interpolation(interpolate);
    let ball = app.world.spawn();
    app.world.insert(ball, SceneId::new());
    app.world.insert(ball, Transform2D::default());
    app.world.insert(ball, Collider2D::Circle { radius: 0.5 });
    let mut body = RigidBody2D::new_dynamic(1.0);
    body.velocity = Vec2::new(SPEED, 0.0);
    app.world.insert(ball, body);
    (app, ball)
}

/// Where `entity` is drawn, in x.
fn drawn_x(app: &App, entity: Entity) -> f32 {
    WorldTransforms2D::drawn(&app.world)
        .matrix(entity)
        .transform_point2(Vec2::ZERO)
        .x
}

/// Where `entity`'s transform says it is, in x.
fn true_x(app: &App, entity: Entity) -> f32 {
    app.world
        .get::<Transform2D>(entity)
        .expect("a transform")
        .translation
        .x
}

/// `frames` frames of [`FRAME`], each drawn position after it.
fn run(app: &mut App, frames: usize, at: impl Fn(&App) -> f32) -> Vec<f32> {
    (0..frames)
        .map(|_| {
            app.advance(FRAME);
            at(app)
        })
        .collect()
}

/// The steps between consecutive positions.
fn spacing(positions: &[f32]) -> Vec<f32> {
    positions.windows(2).map(|w| w[1] - w[0]).collect()
}

/// Asserts every step is within 1 % of a frame's travel at [`SPEED`].
fn assert_even(steps: &[f32], what: &str) {
    let expected = SPEED * FRAME;
    for (i, step) in steps.iter().enumerate() {
        assert!(
            ((step - expected) / expected).abs() <= 0.01,
            "{what}: frame {i} moved {step}, not {expected} ±1 %: {steps:?}"
        );
    }
}

#[test]
fn a_body_at_constant_speed_is_drawn_evenly_spaced() {
    let (mut app, ball) = moving_ball(true);
    // The first tick has not happened before ~2.4 frames: drawn where it
    // started until there is a tick behind it.
    let drawn = run(&mut app, 3 * 144, |app| drawn_x(app, ball));
    assert_even(&spacing(&drawn[4..]), "interpolated");
    // A tick behind the truth, never ahead of it.
    let truth = true_x(&app, ball);
    let behind = truth - drawn[drawn.len() - 1];
    assert!((0.0..=SPEED * TICK * 1.0001).contains(&behind), "{behind}");

    // Without it, the same body judders: two or three frames on one pose,
    // then a tick's jump.
    let (mut off, ball) = moving_ball(false);
    let judder = spacing(&run(&mut off, 3 * 144, |app| drawn_x(app, ball))[4..]);
    let still = judder.iter().filter(|step| step.abs() < 1e-6).count();
    let jumps = judder
        .iter()
        .filter(|step| ((**step - SPEED * TICK) / (SPEED * TICK)).abs() < 0.01)
        .count();
    assert_eq!(still + jumps, judder.len(), "{judder:?}");
    assert!(still > judder.len() / 2, "{still} of {}", judder.len());
}

#[test]
fn a_3d_body_at_constant_speed_is_drawn_evenly_spaced() {
    let (mut app, _) = moving_ball(true);
    let ball = app.world.spawn();
    app.world.insert(ball, Transform3D::default());
    app.world.insert(ball, Collider3D::sphere(0.5));
    let mut body = RigidBody3D::new_dynamic(1.0);
    body.velocity = Vec3::new(0.0, 0.0, -SPEED);
    app.world.insert(ball, body);
    let forward = |app: &App| {
        -WorldTransforms3D::drawn(&app.world)
            .matrix(ball)
            .translation
            .z
    };

    let drawn = run(&mut app, 3 * 144, forward);
    assert_even(&spacing(&drawn[4..]), "interpolated 3D");

    app.set_physics_interpolation(false);
    let judder = spacing(&run(&mut app, 144, forward));
    assert!(
        judder.iter().filter(|step| step.abs() < 1e-6).count() > judder.len() / 2,
        "off, it stands still most frames: {judder:?}"
    );
}

#[test]
fn the_component_holds_the_tick_pose() {
    // Interpolated or not, the transform is the step's, bit for bit, every
    // frame: game code, physics, picking and the network read it.
    let (mut on, ball_on) = moving_ball(true);
    let (mut off, ball_off) = moving_ball(false);
    for frame in 0..300 {
        on.advance(FRAME);
        off.advance(FRAME);
        let (a, b) = (
            on.world.get::<Transform2D>(ball_on).copied(),
            off.world.get::<Transform2D>(ball_off).copied(),
        );
        assert_eq!(a, b, "frame {frame}");
    }
    let drawn = drawn_x(&on, ball_on);
    assert_ne!(drawn, true_x(&on, ball_on), "drawn somewhere else");
    // A pick reads the true pose.
    let picked = WorldTransforms2D::seen_from(&on.world, Vec2::ZERO)
        .matrix(ball_on)
        .transform_point2(Vec2::ZERO)
        .x;
    assert_eq!(picked, true_x(&on, ball_on));
}

/// A ball moving right that the fixed tick teleports to x = 100 on its
/// 30th tick, resetting its interpolation if `reset`; every drawn x.
fn teleported(reset: bool) -> Vec<f32> {
    let (app, ball) = moving_ball(true);
    let ticks = Rc::new(Cell::new(0u32));
    let count = ticks.clone();
    let mut app = app.with_fixed_update(move |tick| {
        count.set(count.get() + 1);
        if count.get() == 30 {
            if let Some(transform) = tick.world.get_mut::<Transform2D>(ball) {
                transform.translation.x = 100.0;
            }
            if reset {
                fanalor_scene::reset_interpolation(tick.world, ball);
            }
        }
    });
    let drawn = run(&mut app, 144, |app| drawn_x(app, ball));
    assert!(ticks.get() > 30, "the teleport happened");
    drawn
}

#[test]
fn a_teleport_after_reset_does_not_slide() {
    // Before the teleport the ball is short of x = 30 × a tick's travel.
    let before = 30.0 * SPEED * TICK;
    let between = |x: &&f32| **x > before + 0.01 && **x < 100.0 - 0.01;

    let reset = teleported(true);
    assert_eq!(
        reset.iter().filter(between).count(),
        0,
        "drawn either on its old track or from where it landed: {reset:?}"
    );
    assert!(reset.iter().any(|x| *x >= 100.0));

    // Without the reset it slides across the gap over a tick.
    let slid = teleported(false);
    assert!(slid.iter().any(|x| between(&x)), "{slid:?}");
}

#[test]
fn a_despawned_body_is_forgotten_and_its_index_starts_unblended() {
    let (mut app, ball) = moving_ball(true);
    run(&mut app, 20, |app| drawn_x(app, ball));
    app.world.despawn(ball);
    app.advance(FRAME);
    assert!(WorldTransforms2D::drawn(&app.world).get(ball).is_none());

    // A new body, likely on the old index: drawn where it is, not where
    // the old one was blended.
    let fresh = app.world.spawn();
    app.world
        .insert(fresh, Transform2D::from_translation(Vec2::new(-40.0, 0.0)));
    app.world.insert(fresh, RigidBody2D::new_dynamic(1.0));
    assert_eq!(drawn_x(&app, fresh), -40.0);
    app.advance(FRAME * 0.1);
    assert_eq!(drawn_x(&app, fresh), -40.0, "spawned after the steps");
}

#[test]
fn a_child_of_an_interpolated_root_follows_the_blend() {
    let (mut app, ball) = moving_ball(true);
    let child = app.world.spawn();
    app.world.insert(child, SceneId::new());
    app.world
        .insert(child, Transform2D::from_translation(Vec2::new(0.0, 2.0)));
    set_parent(&mut app.world, child, ball).expect("a plain reparent");

    let drawn = run(&mut app, 2 * 144, |app| drawn_x(app, child));
    assert_even(&spacing(&drawn[4..]), "the child");
    let transforms = WorldTransforms2D::drawn(&app.world);
    let (root, under) = (
        transforms.matrix(ball).transform_point2(Vec2::ZERO),
        transforms.matrix(child).transform_point2(Vec2::ZERO),
    );
    assert!((under - root - Vec2::new(0.0, 2.0)).length() < 1e-5);
}

#[test]
fn a_camera_follows_the_drawn_pose() {
    let (mut app, ball) = moving_ball(true);
    let id = *app.world.get::<SceneId>(ball).expect("an id");
    let camera = app.world.spawn();
    app.world.insert(camera, Transform2D::default());
    // Snapping, so each frame lands on what it reads.
    let mut follow = CameraFollow2D::new(id);
    follow.smoothing = 0.0;
    app.world.insert(camera, follow);
    let followed = run(&mut app, 2 * 144, |app| true_x(app, camera));
    // A frame behind the ball as drawn, as it was a frame behind the tick.
    assert_even(&spacing(&followed[6..]), "the camera");
}

#[test]
fn off_or_paused_draws_the_tick_pose_bit_for_bit() {
    let (mut off, ball) = moving_ball(false);
    for _ in 0..50 {
        off.advance(FRAME);
        let drawn = WorldTransforms2D::drawn(&off.world).matrix(ball);
        assert_eq!(
            drawn,
            WorldTransforms2D::from_world(&off.world).matrix(ball)
        );
    }
    assert!(
        off.world
            .components::<fanalor_scene::physics_interpolation::TickPoses<Transform2D>>()
            .is_none(),
        "nothing remembered: the draw is 0.4's"
    );

    let (mut on, ball) = moving_ball(true);
    run(&mut on, 50, |app| drawn_x(app, ball));
    on.set_simulating(false);
    on.advance(FRAME);
    assert_eq!(drawn_x(&on, ball), true_x(&on, ball), "paused: where it is");
    // Dragged while paused: drawn where it was put.
    on.world
        .get_mut::<Transform2D>(ball)
        .expect("a transform")
        .translation
        .x = -7.0;
    on.advance(FRAME);
    assert_eq!(drawn_x(&on, ball), -7.0);
}

#[test]
fn the_setting_is_read_from_the_render_settings() {
    let root = fanalor_testkit::scratch_root();
    let mut app = App::default();
    app.load_physics_interpolation(&root);
    assert!(!app.physics_interpolation(), "no file: off");
    std::fs::write(
        root.join(DEFAULT_RENDER_SETTINGS),
        "(version: 1, physics_interpolation: true)",
    )
    .expect("writes");
    let path = fanalor_assets::AssetPath::new(DEFAULT_RENDER_SETTINGS).expect("a path");
    assert!(app.reload_physics_interpolation(&path, &root));
    assert!(app.physics_interpolation());
    let other = fanalor_assets::AssetPath::new("default.input.ron").expect("a path");
    assert!(!app.reload_physics_interpolation(&other, &root));
}
