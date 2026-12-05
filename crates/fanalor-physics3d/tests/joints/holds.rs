//! A fixed joint holding a plank out, a ball's cone and twist, and joints
//! that join nothing.

use super::*;

#[test]
fn a_fixed_joint_holds_a_plank_out_level() {
    let mut scene = Scene::sleepless();
    let plank = scene.body(
        Vec3::new(1.0, 2.0, 0.0),
        Collider3D::cuboid(Vec3::new(1.0, 0.05, 0.2)),
        5.0,
    );
    scene.world.insert(
        plank,
        Joint3D {
            anchor_a: Vec3::new(-1.0, 0.0, 0.0),
            anchor_b: Vec3::new(0.0, 2.0, 0.0),
            kind: JointKind3D::Fixed,
            ..Joint3D::default()
        },
    );
    scene.run(3.0);
    let droop = scene
        .rotation(plank)
        .angle_between(Quat::IDENTITY)
        .to_degrees();
    assert!(droop < 1.0, "the plank drooped {droop}°");
    assert!((scene.position(plank) - Vec3::new(1.0, 2.0, 0.0)).length() < 0.02);
}

#[test]
fn a_ball_joints_cone_and_twist_hold() {
    let mut scene = Scene::sleepless();
    let cone = 30f32.to_radians();
    let arm = scene.body(
        Vec3::new(0.0, 2.0, 0.0),
        Collider3D::cuboid(Vec3::new(0.05, 0.5, 0.05)),
        1.0,
    );
    scene.world.insert(
        arm,
        Joint3D {
            anchor_a: Vec3::new(0.0, 0.5, 0.0),
            anchor_b: Vec3::new(0.0, 2.5, 0.0),
            kind: JointKind3D::Ball {
                axis: Vec3::NEG_Y,
                cone_limit: Some(cone),
                twist_limit: Some(AngleLimit {
                    lower: -0.2,
                    upper: 0.2,
                }),
            },
            ..Joint3D::default()
        },
    );
    // Kicked sideways and spun about its length.
    scene.body_mut(arm).velocity = Vec3::X * 6.0;
    scene.body_mut(arm).angular_velocity = Vec3::new(0.0, 8.0, -12.0);
    let (mut widest, mut most) = (0.0_f32, 0.0_f32);
    for _ in 0..(2.0 / DT) as usize {
        scene.step();
        let q = scene.rotation(arm);
        widest = widest.max((q * Vec3::NEG_Y).angle_between(Vec3::NEG_Y));
        most = most.max(twist_degrees(q, Vec3::Y).abs());
    }
    assert!(
        widest.to_degrees() < 31.0,
        "swung {}° out of a 30° cone",
        widest.to_degrees()
    );
    assert!(most < 12.5, "twisted {most}° past 11.5°");
}

#[test]
fn a_joint_with_a_zero_axis_or_a_missing_body_joins_nothing() {
    let mut scene = Scene::sleepless();
    let flat = scene.body(Vec3::new(0.0, 2.0, 0.0), Collider3D::sphere(0.2), 1.0);
    scene.world.insert(
        flat,
        Joint3D {
            anchor_b: Vec3::new(0.0, 2.0, 0.0),
            kind: JointKind3D::hinge(Vec3::ZERO),
            ..Joint3D::default()
        },
    );
    let orphan = scene.body(Vec3::new(2.0, 2.0, 0.0), Collider3D::sphere(0.2), 1.0);
    scene.world.insert(
        orphan,
        Joint3D {
            b: Some(SceneId::new()),
            ..Joint3D::default()
        },
    );
    scene.run(0.5);
    assert!(scene.position(flat).y < 1.0, "no axis, no hinge");
    assert!(
        scene.position(orphan).y < 1.0,
        "not held to the world instead"
    );
}
