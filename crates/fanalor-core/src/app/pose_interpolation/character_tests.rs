//! A 3D character moved by a game's fixed tick, drawn between its ticks,
//! and a third-person camera aiming at it as drawn this frame.

use super::*;
use std::cell::Cell;
use std::rc::Rc;

use fanalor_ecs::Entity;
use fanalor_physics3d::move_and_slide;
use fanalor_render::glam::Vec3;
use fanalor_scene::{
    CameraFollow3D, CharacterBody3D, Collider3D, ColliderShape3D, SceneId, Transform3D,
    WorldTransforms3D,
};

/// A display that is no multiple of the 60 Hz tick.
const FRAME: f32 = 1.0 / 144.0;
/// Metres a second the character walks at, down −z.
const SPEED: f32 = 3.0;

/// A simulating, interpolating app with a floor and a capsule character
/// on it that the fixed tick walks down −z at [`SPEED`].
fn walking() -> (App, Entity) {
    let mut app = App {
        gravity_3d: Vec3::new(0.0, -9.81, 0.0),
        ..Default::default()
    }
    .with_simulation();
    app.set_physics_interpolation(true);
    let floor = app.world.spawn();
    app.world.insert(
        floor,
        Transform3D::from_translation(Vec3::new(0.0, -0.5, 0.0)),
    );
    app.world
        .insert(floor, Collider3D::cuboid(Vec3::new(50.0, 0.5, 50.0)));
    let player = app.world.spawn();
    app.world.insert(player, SceneId::new());
    app.world.insert(
        player,
        Transform3D::from_translation(Vec3::new(0.0, 0.91, 0.0)),
    );
    app.world.insert(
        player,
        Collider3D::new(ColliderShape3D::Capsule {
            half_height: 0.9,
            radius: 0.3,
        }),
    );
    app.world.insert(player, CharacterBody3D::default());
    let fall = Rc::new(Cell::new(0.0f32));
    let app = app.with_fixed_update(move |tick| {
        let velocity = Vec3::new(0.0, fall.get() + tick.gravity_3d.y * tick.delta, -SPEED);
        if let Some(slide) =
            move_and_slide(tick.world, tick.physics_3d, player, velocity, tick.delta)
        {
            fall.set(slide.velocity.y);
        }
    });
    (app, player)
}

fn drawn(app: &App, entity: Entity) -> Vec3 {
    WorldTransforms3D::drawn(&app.world)
        .matrix(entity)
        .transform_point3(Vec3::ZERO)
}

#[test]
fn a_3d_character_is_drawn_evenly_between_its_ticks() {
    let (mut app, player) = walking();
    let mut last: Option<Vec3> = None;
    for frame in 0..2 * 144 {
        app.advance(FRAME);
        let at = drawn(&app, player);
        if let Some(was) = last.filter(|_| frame > 6) {
            let step = (was - at).z;
            let expected = SPEED * FRAME;
            assert!(
                ((step - expected) / expected).abs() <= 0.01,
                "frame {frame} moved {step}, not {expected} ±1 %"
            );
        }
        last = Some(at);
    }
}

#[test]
fn a_third_person_camera_aims_at_the_character_as_drawn_this_frame() {
    let (mut app, player) = walking();
    let id = *app.world.get::<SceneId>(player).expect("an id");
    let camera = app.world.spawn();
    app.world.insert(camera, Transform3D::default());
    let mut follow = CameraFollow3D::new(id);
    follow.smoothing = 0.0;
    app.world.insert(camera, follow);
    for _ in 0..60 {
        app.advance(FRAME);
        let pivot = drawn(&app, player) + Vec3::new(0.0, 1.5, 0.0);
        let at = app.world.get::<Transform3D>(camera).expect("t").translation;
        // 4 m behind the drawn pivot, on this frame's pose.
        assert!(
            at.distance(pivot + Vec3::Z * 4.0) < 1e-4,
            "{at} from {pivot}"
        );
    }
}
