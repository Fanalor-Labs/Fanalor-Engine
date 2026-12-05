//! Bodies a joint joins pass through each other unless it says otherwise.

use super::*;

#[test]
fn joined_bodies_pass_through_each_other_unless_asked() {
    for collide in [false, true] {
        let mut scene = Scene::sleepless();
        let below = scene.body(
            Vec3::new(0.0, 1.0, 0.0),
            Collider3D::cuboid(Vec3::splat(0.5)),
            1.0,
        );
        scene
            .world
            .insert(below, fanalor_scene::RigidBody3D::new_static());
        let above = scene.body(
            Vec3::new(0.0, 2.2, 0.0),
            Collider3D::cuboid(Vec3::splat(0.5)),
            1.0,
        );
        scene.world.insert(
            above,
            Joint3D {
                b: Some(id(&scene, below)),
                anchor_b: Vec3::new(0.0, 1.2, 0.0),
                collide_connected: collide,
                kind: JointKind3D::prismatic(Vec3::Y),
                ..Joint3D::default()
            },
        );
        scene.run(1.0);
        let y = scene.position(above).y;
        if collide {
            assert!(y > 1.95, "rests on it: {y}");
        } else {
            assert!(y < 1.0, "fell through it along the slider: {y}");
        }
    }
}
