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

/// A character walked a few ticks down the stage's 30° ramp, so it rests
/// on it as a walk leaves it: the ramp, the character, its velocity and
/// its walk.
fn walked_down_a_ramp(scene: &mut Scene) -> (Entity, Entity, Vec3, Option<Vec3>) {
    let turn = Quat::from_rotation_z(30f32.to_radians());
    let ramp = block(
        scene,
        turn * Vec3::new(0.0, -0.5, 0.0),
        Vec3::new(10.0, 0.5, 5.0),
        turn,
    );
    let player = character(scene, Vec3::new(0.0, 0.3, 0.0));
    run(scene, player, Vec3::ZERO, None, 30);
    let walk = Some(Vec3::new(-4.0, 0.0, 0.0));
    let velocity = run(scene, player, Vec3::ZERO, walk, 5);
    assert!(body(scene, player).is_on_floor());
    (ramp, player, velocity, walk)
}

/// What can sit inside a character's skin beside or above it, placed
/// against a character centred at `at`: a crate a centimetre in from the
/// side, a wall half a millimetre in, and a ceiling half a centimetre
/// above the skin, within the lift a refresh casts from.
fn intruders(at: Vec3) -> [(&'static str, Vec3, Vec3); 3] {
    let skin = CharacterBody3D::default().skin;
    [
        (
            "a crate in the skin at the side",
            at + Vec3::new(0.0, 0.0, RADIUS + skin - 0.01 + 0.25),
            Vec3::splat(0.25),
        ),
        (
            "a wall half a millimetre into the skin",
            at + Vec3::new(0.0, 0.0, RADIUS + skin - 0.0005 + 0.5),
            Vec3::new(3.0, 3.0, 0.5),
        ),
        (
            "a low ceiling within reach",
            at + Vec3::new(0.0, HALF_HEIGHT + skin + 0.005 + 0.5, 0.0),
            Vec3::new(3.0, 0.5, 3.0),
        ),
    ]
}

/// Found at stage 156's review: the cast kept only the nearest hit, and
/// anything overlapping the grown shape is met at once, whatever its
/// normal — so a crate, a wall or a ceiling in the skin hid the floor.
#[test]
fn something_in_the_skin_beside_or_above_does_not_hide_the_floor() {
    let mut scene = Scene::new();
    let (ramp, player, _, _) = walked_down_a_ramp(&mut scene);
    let normal = Quat::from_rotation_z(30f32.to_radians()) * Vec3::Y;
    let mut wrong = Vec::new();
    for (what, at, half) in intruders(scene.position(player)) {
        let intruder = block(&mut scene, at, half, Quat::IDENTITY);
        let contact =
            refresh_contact(&mut scene.world, &scene.physics, player).expect("a character");
        let stands = contact.on_floor
            && contact.floor == Some(ramp)
            && (contact.floor_normal - normal).length() < 1e-3
            && !contact.on_wall
            && !contact.on_ceiling;
        if !stands {
            wrong.push(format!("{what}: {contact:?}"));
        }
        scene.world.despawn(intruder);
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The walk down the ramp continued from a refreshed contact ends where
/// it does from the contact the last move kept, a crate pressed against
/// the character or not: what a predicted player pushing one replays.
#[test]
fn the_walk_from_a_refreshed_contact_beside_a_crate_is_the_kept_ones() {
    let ends = [false, true].map(|refreshed| {
        let mut scene = Scene::new();
        let (_, player, velocity, walk) = walked_down_a_ramp(&mut scene);
        let (_, at, half) = intruders(scene.position(player))[0];
        block(&mut scene, at, half, Quat::IDENTITY);
        if refreshed {
            scene
                .world
                .get_mut::<CharacterBody3D>(player)
                .expect("a character")
                .contact = CharacterContact3D::default();
            refresh_contact(&mut scene.world, &scene.physics, player).expect("a character");
        }
        run(&mut scene, player, velocity, walk, 1);
        assert!(body(&scene, player).is_on_floor(), "refreshed {refreshed}");
        scene.position(player)
    });
    let error = (ends[1] - ends[0]).length();
    assert!(error < 1e-4, "{error} m from the kept contact's move");
}
