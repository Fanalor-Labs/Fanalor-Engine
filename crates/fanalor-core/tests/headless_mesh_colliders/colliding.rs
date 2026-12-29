//! A ball on a mesh floor, headless: it rests, and it follows the floor's
//! file when it is saved again.

use fanalor_assets::{AssetPath, ModelColliders};
use fanalor_core::{App, Headless};
use fanalor_ecs::Entity;
use fanalor_render::glam::Vec3;
use fanalor_scene::{Collider3D, RigidBody3D, SceneId, Transform3D};
use fanalor_testkit::scratch_root;

use crate::alone;
use crate::models::{floor_gltf, place_model, FRAME};

/// A dynamic ball of radius 0.5 m, its centre `height` m up.
fn drop_ball(app: &mut App, height: f32) -> Entity {
    let ball = app.world.spawn();
    app.world.insert(ball, SceneId::new());
    app.world.insert(
        ball,
        Transform3D::from_translation(Vec3::new(0.0, height, 0.0)),
    );
    app.world.insert(ball, Collider3D::sphere(0.5));
    app.world.insert(ball, RigidBody3D::new_dynamic(1.0));
    ball
}

/// The height of `entity`'s transform.
fn height_of(session: &Headless, entity: Entity) -> f32 {
    session
        .world()
        .get::<Transform3D>(entity)
        .expect("a transform")
        .translation
        .y
}

#[test]
fn acceptance_1_a_ball_rests_on_a_mesh_floor_headless() {
    let _alone = alone();
    fanalor_core::logging::init(false);
    let root = scratch_root();
    let mut app = App::default().with_asset_root(root.path());
    app.gravity_3d = Vec3::new(0.0, -9.81, 0.0);
    place_model(
        &mut app,
        root.path(),
        "models/floor.gltf",
        &floor_gltf(0.0),
        ModelColliders::Mesh,
        Transform3D::default(),
    );
    let ball = drop_ball(&mut app, 2.0);
    let mut session = Headless::new(app);
    session.take_logs();

    session.step(120, FRAME);

    let y = height_of(&session, ball);
    assert!((y - 0.5).abs() < 0.02, "the ball rests at y = {y}");
    let refused = session
        .take_logs()
        .into_iter()
        .filter(|line| line.message.contains("does not collide"))
        .count();
    assert_eq!(refused, 0, "\"does not collide\" lines");
}

#[test]
fn a_mesh_floor_saved_again_headless_drops_the_ball_onto_it() {
    let root = scratch_root();
    let mut app = App::default().with_asset_root(root.path());
    app.gravity_3d = Vec3::new(0.0, -9.81, 0.0);
    place_model(
        &mut app,
        root.path(),
        "models/lowered.gltf",
        &floor_gltf(0.0),
        ModelColliders::Mesh,
        Transform3D::default(),
    );
    let ball = drop_ball(&mut app, 2.0);
    let mut session = Headless::new(app);
    session.step(120, FRAME);
    assert!((height_of(&session, ball) - 0.5).abs() < 0.02);

    // The floor's file saved a metre lower, with no renderer to reload
    // its images: its triangles are read again, and the ball falls onto
    // them.
    std::fs::write(root.join("models/lowered.gltf"), floor_gltf(-1.0)).expect("written");
    session.reload(&AssetPath::new("models/lowered.gltf").expect("valid"));
    session.step(120, FRAME);

    let y = height_of(&session, ball);
    assert!((y + 0.5).abs() < 0.02, "the ball rests at y = {y}");
}
