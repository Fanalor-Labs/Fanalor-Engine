//! Carried by moving floors: a rotating platform, a lift, and one gone.

use super::*;
use fanalor_scene::{BodyType, RigidBody3D};

/// A kinematic disc-like slab 3 m to each side, its top at y = 0,
/// turning about +y at `spin` rad/s.
fn turntable(scene: &mut Scene, spin: f32) -> Entity {
    let table = block(
        scene,
        Vec3::new(0.0, -0.25, 0.0),
        Vec3::new(3.0, 0.25, 3.0),
        Quat::IDENTITY,
    );
    scene.world.insert(
        table,
        RigidBody3D {
            body_type: BodyType::Kinematic,
            angular_velocity: Vec3::new(0.0, spin, 0.0),
            ..RigidBody3D::default()
        },
    );
    table
}

#[test]
fn a_character_rides_a_rotating_platform_round_its_centre() {
    let mut scene = Scene::new();
    let table = turntable(&mut scene, 1.0);
    let player = character(&mut scene, Vec3::new(2.0, 0.0, 0.0));
    scene
        .world
        .get_mut::<CharacterBody3D>(player)
        .expect("a character")
        .carry_rotation = true;
    run(&mut scene, player, Vec3::ZERO, None, 1);
    let table_start = scene.rotation(table);
    let ticks = 90;
    run(&mut scene, player, Vec3::ZERO, None, ticks);
    // Each move carries the character by the step before it: by as many
    // steps as the table took since it was measured.
    let carried = (scene.rotation(table) * table_start.inverse())
        .to_axis_angle()
        .1;
    let expected = Quat::from_rotation_y(carried) * Vec3::new(2.0, 0.0, 0.0);
    let at = scene.position(player);
    assert!(
        Vec3::new(at.x, 0.0, at.z).distance(expected) < 0.02,
        "at {at}, expected {expected} after {carried} rad"
    );
    assert!(body(&scene, player).is_on_floor());
    // Turned with it, about up only.
    let (axis, angle) = scene.rotation(player).to_axis_angle();
    assert!(axis.distance(Vec3::Y) < 1e-3, "{axis}");
    assert!((angle - carried).abs() < 0.02, "{angle} against {carried}");
}

#[test]
fn a_platform_moved_by_hand_carries_and_one_gone_carries_nothing() {
    let mut scene = Scene::new();
    let lift = block(
        &mut scene,
        Vec3::new(0.0, -0.25, 0.0),
        Vec3::new(2.0, 0.25, 2.0),
        Quat::IDENTITY,
    );
    let player = character(&mut scene, Vec3::ZERO);
    run(&mut scene, player, Vec3::ZERO, None, 5);
    let start = scene.position(player);
    for _ in 0..30 {
        // An animation, or the game, moving it: no velocity to read.
        scene
            .world
            .get_mut::<Transform3D>(lift)
            .expect("t")
            .translation += Vec3::new(0.02, 0.01, 0.0);
        run(&mut scene, player, Vec3::ZERO, None, 1);
    }
    let moved = scene.position(player) - start;
    assert!(moved.distance(Vec3::new(0.6, 0.3, 0.0)) < 1e-3, "{moved}");
    let platform = body(&scene, player).contact.platform_velocity;
    assert!(
        platform.distance(Vec3::new(1.2, 0.6, 0.0)) < 1e-2,
        "{platform}"
    );

    scene.world.despawn(lift);
    run(&mut scene, player, Vec3::ZERO, None, 1);
    assert!(!body(&scene, player).is_on_floor());
    assert_eq!(body(&scene, player).contact.platform_velocity, Vec3::ZERO);
}
