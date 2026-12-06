//! A slider stopping at both ends.

use super::*;

#[test]
fn a_slider_stops_at_each_limit_within_a_centimetre() {
    let mut scene = Scene::sleepless();
    let slider = scene.body(
        Vec3::new(0.0, 1.0, 0.0),
        Collider3D::cuboid(Vec3::splat(0.2)),
        2.0,
    );
    let joint = |speed: f32| Joint3D {
        anchor_b: Vec3::new(0.0, 1.0, 0.0),
        kind: JointKind3D::Prismatic {
            axis: Vec3::X,
            limit: Some(TranslationLimit {
                lower: -0.5,
                upper: 1.0,
            }),
            motor: Some(LinearMotor {
                speed,
                max_force: 200.0,
            }),
            spring: None,
        },
        ..Joint3D::default()
    };
    scene.world.insert(slider, joint(1.5));
    scene.run(2.0);
    let at = scene.position(slider);
    assert!(
        (at.x - 1.0).abs() < 0.01,
        "driven out, stopped at x = {}",
        at.x
    );
    assert!(
        (at - Vec3::new(at.x, 1.0, 0.0)).length() < 0.01,
        "off its line: {at}"
    );
    let turned = scene.rotation(slider).angle_between(Quat::IDENTITY);
    assert!(turned.to_degrees() < 1.0, "turned {}°", turned.to_degrees());

    scene.world.insert(slider, joint(-1.5));
    scene.run(2.0);
    let at = scene.position(slider);
    assert!(
        (at.x + 0.5).abs() < 0.01,
        "driven back, stopped at x = {}",
        at.x
    );
}
