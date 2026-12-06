//! A contact re-derived where the character stands (stage 156): what a
//! prediction rolled back to the server's state needs before it replays.

use super::*;
use fanalor_physics3d::refresh_contact;
use fanalor_scene::CharacterContact3D;

#[test]
fn a_contact_emptied_by_a_rollback_is_re_derived_and_the_snap_holds() {
    for refreshed in [false, true] {
        let mut scene = Scene::new();
        // A 30° ramp rising towards +x, its surface through the origin.
        let turn = Quat::from_rotation_z(30f32.to_radians());
        let ramp = block(
            &mut scene,
            turn * Vec3::new(0.0, -0.5, 0.0),
            Vec3::new(10.0, 0.5, 5.0),
            turn,
        );
        let player = character(&mut scene, Vec3::new(0.0, 0.3, 0.0));
        run(&mut scene, player, Vec3::ZERO, None, 30);
        assert!(body(&scene, player).is_on_floor());
        // Down the slope at 4 m/s across: only the snap keeps it on.
        let walk = Some(Vec3::new(-4.0, 0.0, 0.0));
        let velocity = run(&mut scene, player, Vec3::ZERO, walk, 5);
        assert!(body(&scene, player).is_on_floor());
        let at = scene.position(player);

        // Rolled back: the contact is the component's default.
        scene
            .world
            .get_mut::<CharacterBody3D>(player)
            .expect("a character")
            .contact = CharacterContact3D::default();
        if refreshed {
            let contact =
                refresh_contact(&mut scene.world, &scene.physics, player).expect("a character");
            assert!(contact.on_floor && !contact.on_wall && !contact.on_ceiling);
            assert_eq!(contact.floor, Some(ramp));
            let normal = turn * Vec3::Y;
            assert!(
                (contact.floor_normal - normal).length() < 1e-3,
                "{contact:?}"
            );
            let pose = contact.floor_pose.expect("the ramp's pose now");
            assert!((pose.1.angle_between(turn)) < 1e-5);
            assert_eq!(scene.position(player), at, "not moved");
            assert_eq!(body(&scene, player).contact, contact, "stored");
        }
        run(&mut scene, player, velocity, walk, 1);
        assert_eq!(
            body(&scene, player).is_on_floor(),
            refreshed,
            "refreshed {refreshed}: the first move after the rollback snapped"
        );
    }
}

#[test]
fn in_the_air_or_against_a_wall_it_touches_only_a_floor_below() {
    let mut scene = Scene::new();
    let floor = scene.floor(50.0);
    // A wall whose face is at x = 2.
    block(
        &mut scene,
        Vec3::new(2.5, 1.0, 0.0),
        Vec3::new(0.5, 1.0, 5.0),
        Quat::IDENTITY,
    );
    let player = character(&mut scene, Vec3::new(0.0, 1.0, 0.0));
    run(
        &mut scene,
        player,
        Vec3::ZERO,
        Some(Vec3::new(4.0, 0.0, 0.0)),
        60,
    );
    assert!(body(&scene, player).is_on_floor() && body(&scene, player).is_on_wall());
    let contact = refresh_contact(&mut scene.world, &scene.physics, player).expect("a character");
    assert!(
        contact.on_floor && !contact.on_wall,
        "a move of nothing: {contact:?}"
    );
    assert_eq!(contact.floor, Some(floor));

    // Put a metre up: nothing within its skin.
    let mut up = *scene.world.get::<Transform3D>(player).expect("placed");
    up.translation.y += 1.0;
    scene.world.insert(player, up);
    let contact = refresh_contact(&mut scene.world, &scene.physics, player).expect("a character");
    assert_eq!(contact, CharacterContact3D::default());
    assert!(
        refresh_contact(&mut scene.world, &scene.physics, floor).is_none(),
        "no character"
    );
}

/// Poses a walk down a slope left its character at, resting a rounding
/// from the surface (found by `predicted_contact`'s 3D walk): a cast
/// starting inside the touch band met the floor at some and not others.
/// Each stands on it.
#[test]
fn every_pose_resting_on_a_slope_stands_on_it() {
    let mut scene = Scene::new();
    let turn = Quat::from_rotation_z(30f32.to_radians());
    block(
        &mut scene,
        turn * Vec3::new(0.0, -0.5, 0.0),
        Vec3::new(40.0, 0.5, 5.0),
        turn,
    );
    for (x, y) in [
        (9.133334f32, 6.232132f32),
        (9.2, 6.2700934),
        (7.466669, 5.269308),
        (9.066668, 6.1931133),
    ] {
        let player = character(&mut scene, Vec3::ZERO);
        scene
            .world
            .insert(player, Transform3D::from_translation(Vec3::new(x, y, 0.0)));
        let contact =
            refresh_contact(&mut scene.world, &scene.physics, player).expect("a character");
        assert!(contact.on_floor, "on the slope at ({x}, {y}): {contact:?}");
        scene.world.despawn(player);
    }
}
