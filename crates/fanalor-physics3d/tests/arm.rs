//! A third-person camera's arm against the 3D world: shortened behind a
//! wall, let out again once it is gone, never stopped by its own target.

mod common;

use common::{Scene, DT};
use fanalor_physics3d::SpringArm;
use fanalor_render::glam::Vec3;
use fanalor_scene::camera_rig::update_3d;
use fanalor_scene::hierarchy::set_parent;
use fanalor_scene::{
    CameraFollow3D, CharacterBody3D, Collider3D, ColliderShape3D, SceneId, Sensor, Transform3D,
};

fn still(_: &str, _: &str) -> f32 {
    0.0
}

#[test]
fn the_arm_shortens_behind_a_wall_and_recovers() {
    let mut scene = Scene::new();
    scene.floor(20.0);
    // A character whose model carries a collider right where the arm runs:
    // the target's own, never in the way.
    let player = scene.spawn(Transform3D::from_translation(Vec3::new(0.0, 0.91, 0.0)));
    scene.world.insert(
        player,
        Collider3D::new(ColliderShape3D::Capsule {
            half_height: 0.9,
            radius: 0.3,
        }),
    );
    scene.world.insert(player, CharacterBody3D::default());
    let pack = scene.spawn(Transform3D::from_translation(Vec3::new(0.0, 0.6, 0.6)));
    scene.world.insert(pack, Collider3D::sphere(0.3));
    set_parent(&mut scene.world, pack, player).expect("its model");
    // A sensor across the arm: a trigger does not push the camera in.
    let trigger = scene.spawn(Transform3D::from_translation(Vec3::new(0.0, 2.4, 3.0)));
    scene
        .world
        .insert(trigger, Collider3D::cuboid(Vec3::splat(0.5)));
    scene.world.insert(trigger, Sensor);
    // A wall behind, its face 1.75 m behind the pivot.
    let wall = scene.spawn(Transform3D::from_translation(Vec3::new(0.0, 2.0, 2.0)));
    scene
        .world
        .insert(wall, Collider3D::cuboid(Vec3::new(3.0, 2.0, 0.25)));

    let id = *scene.world.get::<SceneId>(player).expect("an id");
    let camera = scene.spawn(Transform3D::default());
    scene.world.insert(camera, CameraFollow3D::new(id));
    scene.step();
    let behind = |scene: &Scene| scene.position(camera).z;
    let frame = |scene: &mut Scene| {
        update_3d(
            &mut scene.world,
            DT,
            &still,
            &SpringArm::new(&scene.physics),
        )
    };

    frame(&mut scene);
    // In front of the wall by the arm's 0.2 m ball, on the first frame.
    assert!((behind(&scene) - 1.55).abs() < 1e-3, "{}", behind(&scene));

    scene.world.despawn(wall);
    scene.step();
    frame(&mut scene);
    let first = behind(&scene);
    assert!(first > 1.55 && first < 4.0, "let out smoothly: {first}");
    for _ in 0..120 {
        frame(&mut scene);
    }
    assert!((behind(&scene) - 4.0).abs() < 1e-3, "{}", behind(&scene));
}

#[test]
fn a_camera_in_a_wall_at_the_pivot_comes_in_to_it() {
    let mut scene = Scene::new();
    let player = scene.spawn(Transform3D::default());
    // A slab the pivot is inside.
    let slab = scene.spawn(Transform3D::from_translation(Vec3::new(0.0, 1.5, 0.0)));
    scene
        .world
        .insert(slab, Collider3D::cuboid(Vec3::new(2.0, 0.5, 2.0)));
    let id = *scene.world.get::<SceneId>(player).expect("an id");
    let camera = scene.spawn(Transform3D::default());
    scene.world.insert(camera, CameraFollow3D::new(id));
    scene.step();
    update_3d(
        &mut scene.world,
        DT,
        &still,
        &SpringArm::new(&scene.physics),
    );
    assert!(scene.position(camera).distance(Vec3::new(0.0, 1.5, 0.0)) < 1e-4);
}
