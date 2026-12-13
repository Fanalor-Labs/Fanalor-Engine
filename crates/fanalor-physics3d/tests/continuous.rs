//! A fast body is stopped at a thin wall, not passed through it.

mod common;

use common::Scene;
use fanalor_render::glam::Vec3;
use fanalor_scene::{BodyType, Collider3D, CollisionLayers, RigidBody3D, Transform3D};

/// A wall 5 cm thick, its near face at x = 9.975, 4 m tall and wide.
fn thin_wall(scene: &mut Scene) -> fanalor_ecs::Entity {
    let wall = scene.spawn(Transform3D::from_translation(Vec3::new(10.0, 0.0, 0.0)));
    scene
        .world
        .insert(wall, Collider3D::cuboid(Vec3::new(0.025, 2.0, 2.0)));
    wall
}

/// A 10 cm ball at the origin fired along +x at `speed` m/s, in no gravity
/// worth the name over a step: what reaches the wall in one step.
fn fired(scene: &mut Scene, speed: f32) -> fanalor_ecs::Entity {
    let ball = scene.body(Vec3::ZERO, Collider3D::sphere(0.1), 1.0);
    scene.body_mut(ball).velocity = Vec3::new(speed, 0.0, 0.0);
    scene.body_mut(ball).gravity_scale = 0.0;
    ball
}

#[test]
fn a_body_at_300_metres_a_second_does_not_tunnel_a_5_cm_wall() {
    let mut scene = Scene::sleepless();
    thin_wall(&mut scene);
    // 5 m a step at 60 Hz: the wall is 0.05 m of it.
    let ball = fired(&mut scene, 300.0);
    let mut furthest = f32::MIN;
    for _ in 0..30 {
        scene.step();
        furthest = furthest.max(scene.position(ball).x);
    }
    // Its centre never past the near face less its radius (9.875), but for
    // the solver's softness: within a millimetre.
    assert!(furthest < 9.875 + 1e-3, "reached x = {furthest}");
    assert!(
        furthest > 9.0,
        "stopped at the wall, not before: {furthest}"
    );
    assert!(scene.velocity(ball).x <= 1e-3, "{:?}", scene.velocity(ball));
}

#[test]
fn with_continuous_collision_off_the_same_ball_tunnels() {
    let mut scene = Scene::sleepless();
    scene.physics.params_mut().continuous = false;
    thin_wall(&mut scene);
    let ball = fired(&mut scene, 300.0);
    scene.run(0.5);
    assert!(scene.position(ball).x > 20.0, "{:?}", scene.position(ball));
}

#[test]
fn a_fast_fall_lands_on_a_thin_floor_and_reports_one_contact() {
    let mut scene = Scene::sleepless();
    let floor = scene.spawn(Transform3D::from_translation(Vec3::new(0.0, -0.025, 0.0)));
    scene
        .world
        .insert(floor, Collider3D::cuboid(Vec3::new(5.0, 0.025, 5.0)));
    let crate_ = scene.body(
        Vec3::new(0.0, 20.0, 0.0),
        Collider3D::cuboid(Vec3::splat(0.2)),
        1.0,
    );
    scene.body_mut(crate_).velocity = Vec3::new(0.0, -300.0, 0.0);
    let mut lowest = f32::MAX;
    let mut landed = false;
    for _ in 0..60 {
        let before = scene.position(crate_).y;
        scene.step();
        lowest = lowest.min(scene.position(crate_).y);
        let began = scene
            .physics
            .events()
            .iter()
            .any(|event| event.touch == fanalor_scene::Touch::Began);
        // The speculative contact that stops it is about to happen, not
        // touching: no event until it has.
        if began && !landed {
            assert!(before < 5.2, "a touch reported {before} m up");
            landed = true;
        }
    }
    assert!(landed);
    // Never into the floor: its centre at least its half size, 0.2, above
    // the floor's top, a soft contact's centimetre aside — however a box
    // that hit a floor at 300 m/s then tumbles.
    assert!(lowest > 0.19, "sank to {lowest}");
    let at = scene.position(crate_);
    assert!(
        at.y > 0.19 && at.x.abs() < 5.0 && at.z.abs() < 5.0,
        "{at:?}"
    );
}

#[test]
fn a_wall_on_a_layer_the_body_does_not_see_is_passed() {
    let mut scene = Scene::sleepless();
    let wall = thin_wall(&mut scene);
    scene.world.insert(
        wall,
        CollisionLayers {
            layers: 0b10,
            mask: CollisionLayers::ALL,
        },
    );
    let ball = fired(&mut scene, 300.0);
    scene.world.insert(
        ball,
        CollisionLayers {
            layers: 0b01,
            mask: 0b01,
        },
    );
    scene.run(0.5);
    assert!(scene.position(ball).x > 20.0, "{:?}", scene.position(ball));
}

#[test]
fn a_spinning_bar_is_stopped_short_of_a_thin_wall() {
    let mut scene = Scene::sleepless();
    // The wall's near face at x = 9.975; a 2 m bar whose end sweeps it.
    thin_wall(&mut scene);
    let bar = scene.body(
        Vec3::new(8.5, 0.0, 0.0),
        Collider3D::cuboid(Vec3::new(1.0, 0.05, 0.05)),
        1.0,
    );
    scene.body_mut(bar).gravity_scale = 0.0;
    scene.body_mut(bar).angular_velocity = Vec3::new(0.0, 60.0, 0.0);
    scene.body_mut(bar).velocity = Vec3::new(20.0, 0.0, 0.0);
    for _ in 0..60 {
        scene.step();
        let transform = scene.transform(bar);
        // Its furthest point along x: the centre plus the turned half.
        let reach = (transform.rotation * Vec3::X).x.abs() * 1.0
            + (transform.rotation * Vec3::Z).x.abs() * 0.05
            + (transform.rotation * Vec3::Y).x.abs() * 0.05;
        let front = transform.translation.x + reach;
        assert!(front < 10.03, "its end passed into the wall: {front}");
    }
}

#[test]
fn a_kinematic_wall_moving_away_is_not_swept_where_it_started() {
    // A thin kinematic wall leaving at 100 m/s, and a ball after it at
    // 70: the ball never reaches it, so nothing stops it.
    let mut scene = Scene::sleepless();
    let wall = scene.spawn(Transform3D::from_translation(Vec3::new(1.0, 0.0, 0.0)));
    scene
        .world
        .insert(wall, Collider3D::cuboid(Vec3::new(0.025, 2.0, 2.0)));
    scene.world.insert(
        wall,
        RigidBody3D {
            body_type: BodyType::Kinematic,
            velocity: Vec3::new(100.0, 0.0, 0.0),
            ..RigidBody3D::default()
        },
    );
    let ball = scene.body(Vec3::ZERO, Collider3D::sphere(0.1), 1.0);
    scene.body_mut(ball).velocity = Vec3::new(70.0, 0.0, 0.0);
    scene.body_mut(ball).gravity_scale = 0.0;
    scene.step();
    let x = scene.position(ball).x;
    assert!(
        (x - 70.0 * common::DT).abs() < 1e-3,
        "the ball stopped at {x}"
    );
}

/// 2D's `a_fast_bounce_off_a_face_it_never_overlaps_still_began`, in 3D: a
/// bouncy 0.2 m ball at 7 to 10 m/s — fast at 60 Hz, stopped ahead of the
/// solve — into a static box from offsets that end each step a different
/// rounding error from its face. 3D says a pair touches while it has a
/// point within the speculative distance, so the stop is a `Began` (at
/// the latest the step after, from where it stopped) and then an `Ended`.
#[test]
fn a_fast_bounce_off_a_face_is_a_began_and_an_ended() {
    use fanalor_scene::Touch;

    let mut silent = Vec::new();
    for speed in [7.0, 8.5, 10.0] {
        for start in 0..40 {
            let mut scene = Scene::sleepless();
            let brick = scene.spawn(Transform3D::from_translation(Vec3::new(0.0, 1.4, 0.0)));
            scene
                .world
                .insert(brick, Collider3D::cuboid(Vec3::new(0.8, 0.22, 0.8)));
            scene.surface(brick, 0.0, 1.0);
            let ball = scene.body(
                Vec3::new(0.0, start as f32 * 0.0137, 0.0),
                Collider3D::sphere(0.2),
                1.0,
            );
            scene.surface(ball, 0.0, 1.0);
            scene.body_mut(ball).velocity = Vec3::new(0.0, speed, 0.0);
            scene.body_mut(ball).gravity_scale = 0.0;
            let (mut began, mut ended) = (0, 0);
            for _ in 0..60 {
                scene.step();
                for event in scene.physics.events() {
                    match event.touch {
                        Touch::Began => began += 1,
                        Touch::Ended => ended += 1,
                    }
                }
            }
            assert!(scene.velocity(ball).y < 0.0, "it bounced back");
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
