//! A door stopping at its hinge's limit, and a motor turning its wheel.

use super::*;

/// A 1 m by 2 m door, 10 cm thick, hung by its left edge on a hinge to the
/// world along +Y with `limit`, given `spin` about the hinge.
fn door(scene: &mut Scene, limit: Option<AngleLimit>, spin: f32) -> Entity {
    let door = scene.body(
        Vec3::new(0.5, 1.0, 0.0),
        Collider3D::cuboid(Vec3::new(0.5, 1.0, 0.05)),
        20.0,
    );
    scene.body_mut(door).angular_velocity = Vec3::Y * spin;
    scene.body_mut(door).velocity = Vec3::NEG_Z * spin * 0.5;
    scene.world.insert(
        door,
        Joint3D {
            anchor_a: Vec3::new(-0.5, 0.0, 0.0),
            anchor_b: Vec3::new(0.0, 1.0, 0.0),
            kind: JointKind3D::Hinge {
                axis: Vec3::Y,
                limit,
                motor: None,
                spring: None,
            },
            ..Joint3D::default()
        },
    );
    door
}

#[test]
fn a_door_on_a_hinge_stops_at_its_limit_within_a_degree() {
    let mut scene = Scene::sleepless();
    let limit = AngleLimit {
        lower: 0.0,
        upper: 90f32.to_radians(),
    };
    let door = door(&mut scene, Some(limit), 3.0);
    let mut widest = 0.0_f32;
    for _ in 0..(3.0 / DT) as usize {
        scene.step();
        widest = widest.max(twist_degrees(scene.rotation(door), Vec3::Y));
    }
    let angle = twist_degrees(scene.rotation(door), Vec3::Y);
    assert!((angle - 90.0).abs() < 1.0, "the door stands at {angle}°");
    assert!(widest < 91.0, "it swung past the limit to {widest}°");
    // On its hinge all the while: the edge where it hangs did not move.
    let edge = anchor_of(&scene, door, Vec3::new(-0.5, 0.0, 0.0));
    assert!((edge - Vec3::Y).length() < 0.01, "the hinge parted: {edge}");
    // The axis held: the door still stands upright.
    let up = scene.rotation(door) * Vec3::Y;
    assert!(up.angle_between(Vec3::Y).to_degrees() < 1.0, "tilted: {up}");

    // Swung the other way, it stops at the lower limit.
    scene.body_mut(door).angular_velocity = Vec3::NEG_Y * 4.0;
    scene.run(3.0);
    let angle = twist_degrees(scene.rotation(door), Vec3::Y);
    assert!(
        angle.abs() < 1.0,
        "the door stands at {angle}° at the lower limit"
    );
}

#[test]
fn a_motorised_hinge_reaches_its_speed_within_two_percent() {
    let mut scene = Scene::sleepless();
    let speed = std::f32::consts::TAU;
    let wheel = scene.body(Vec3::new(0.0, 2.0, 0.0), Collider3D::sphere(0.5), 5.0);
    scene.world.insert(
        wheel,
        Joint3D {
            anchor_b: Vec3::new(0.0, 2.0, 0.0),
            kind: JointKind3D::Hinge {
                axis: Vec3::Z,
                limit: None,
                motor: Some(Motor {
                    speed,
                    max_torque: 50.0,
                }),
                spring: None,
            },
            ..Joint3D::default()
        },
    );
    scene.run(1.0);
    let spin = scene.body_mut(wheel).angular_velocity;
    assert!(
        (spin.z - speed).abs() < 0.02 * speed,
        "turning at {} rad/s for {speed}",
        spin.z
    );
    assert!(spin.truncate().length() < 0.02 * speed, "wobbling: {spin}");
    assert!(
        (scene.position(wheel) - Vec3::new(0.0, 2.0, 0.0)).length() < 0.01,
        "the axle sagged to {}",
        scene.position(wheel)
    );
}
