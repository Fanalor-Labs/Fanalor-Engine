//! A joint breaking once past its force.

use super::*;

#[test]
fn a_joint_breaks_past_its_force_once_and_one_under_it_holds() {
    let mut scene = Scene::sleepless();
    let hang = |scene: &mut Scene, x: f32, mass: f32| {
        let body = scene.body(Vec3::new(x, 2.0, 0.0), Collider3D::sphere(0.2), mass);
        scene.world.insert(
            body,
            Joint3D {
                anchor_b: Vec3::new(x, 2.0, 0.0),
                kind: JointKind3D::Fixed,
                break_force: Some(50.0),
                ..Joint3D::default()
            },
        );
        body
    };
    // 9.81 N and 98.1 N against a 50 N threshold.
    let light = hang(&mut scene, 0.0, 1.0);
    let heavy = hang(&mut scene, 3.0, 10.0);
    let mut broken = Vec::new();
    for _ in 0..60 {
        scene.step();
        broken.extend_from_slice(scene.physics.broken_joints());
    }
    assert_eq!(broken.len(), 1, "{broken:?}");
    let event = broken[0];
    assert_eq!((event.entity, event.a, event.b), (heavy, heavy, None));
    assert!(event.joined(heavy) && !event.joined(light));
    assert!(
        (event.force - 98.1).abs() < 0.05 * 98.1,
        "broke under {} N",
        event.force
    );
    assert!(scene.world.get::<Joint3D>(heavy).is_none(), "removed");
    assert!(scene.world.get::<Joint3D>(light).is_some(), "held");
    assert!(scene.position(heavy).y < 0.0, "fell once let go");
    assert!((scene.position(light).y - 2.0).abs() < 0.01);
}
