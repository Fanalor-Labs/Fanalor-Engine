//! Joints and sleep: a joint links its bodies' islands, a motor keeps one
//! awake, and a sleeper wakes when the joint holding it goes.

use super::*;

#[test]
fn a_hanging_pendulum_sleeps_and_a_driven_wheel_does_not() {
    let mut scene = Scene::new();
    let pendulum = scene.body(Vec3::new(0.0, 1.0, 0.0), Collider3D::sphere(0.2), 1.0);
    scene.world.insert(
        pendulum,
        Joint3D {
            anchor_a: Vec3::new(0.0, 1.0, 0.0),
            anchor_b: Vec3::new(0.0, 2.0, 0.0),
            ..Joint3D::default()
        },
    );
    let wheel = scene.body(Vec3::new(3.0, 1.0, 0.0), Collider3D::sphere(0.3), 1.0);
    scene.world.insert(
        wheel,
        Joint3D {
            anchor_b: Vec3::new(3.0, 1.0, 0.0),
            kind: JointKind3D::Hinge {
                axis: Vec3::Z,
                limit: None,
                motor: Some(Motor {
                    speed: 1.0,
                    max_torque: 10.0,
                }),
                spring: None,
            },
            ..Joint3D::default()
        },
    );
    scene.run(3.0);
    assert!(
        scene.physics.is_asleep(pendulum),
        "hanging still, it sleeps"
    );
    assert!(!scene.physics.is_asleep(wheel), "a motor keeps it awake");

    // The joint holding the sleeper goes: it wakes and falls.
    scene.world.remove::<Joint3D>(pendulum);
    scene.run(0.5);
    assert!(!scene.physics.is_asleep(pendulum));
    assert!(
        scene.position(pendulum).y < 0.0,
        "fell: {}",
        scene.position(pendulum)
    );
}
