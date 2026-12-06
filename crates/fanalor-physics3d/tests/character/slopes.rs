//! Standing on a slope, sliding off a steep one, and walking up one at
//! constant speed.

use super::*;

/// A ramp rising towards +x at `degrees`, its surface through the origin.
fn ramp(scene: &mut Scene, degrees: f32) -> Entity {
    let turn = Quat::from_rotation_z(degrees.to_radians());
    // A slab 20 m long, 1 m thick, its top face's centre at the origin.
    block(
        scene,
        turn * Vec3::new(0.0, -0.5, 0.0),
        Vec3::new(10.0, 0.5, 5.0),
        turn,
    )
}

/// A character dropped onto the ramp a little above its surface at x = 0.
fn on_ramp(scene: &mut Scene) -> Entity {
    character(scene, Vec3::new(0.0, 0.3, 0.0))
}

#[test]
fn a_character_stands_on_a_40_degree_slope_and_slides_off_a_60_degree_one() {
    let mut scene = Scene::new();
    ramp(&mut scene, 40.0);
    let player = on_ramp(&mut scene);
    run(&mut scene, player, Vec3::ZERO, None, 30);
    assert!(body(&scene, player).is_on_floor());
    let rest = scene.position(player);
    run(&mut scene, player, Vec3::ZERO, None, 120);
    // Two seconds standing: not a millimetre down it.
    let moved = scene.position(player) - rest;
    assert!(moved.length() < 1e-3, "{moved}");

    let mut scene = Scene::new();
    ramp(&mut scene, 60.0);
    let player = on_ramp(&mut scene);
    let start = scene.position(player);
    run(&mut scene, player, Vec3::ZERO, None, 60);
    let moved = scene.position(player) - start;
    // A wall, not a floor: slid down it, more than a metre in a second,
    // and down the slope, not into it.
    assert!(!body(&scene, player).is_on_floor());
    assert!(moved.y < -1.0, "{moved}");
    assert!(moved.x < -0.5, "{moved}");
}

#[test]
fn a_walk_up_a_slope_keeps_its_horizontal_speed_within_2_percent() {
    let mut scene = Scene::new();
    ramp(&mut scene, 25.0);
    let player = on_ramp(&mut scene);
    scene
        .world
        .get_mut::<CharacterBody3D>(player)
        .expect("a character")
        .constant_speed_on_slopes = true;
    run(&mut scene, player, Vec3::ZERO, None, 20);
    assert!(body(&scene, player).is_on_floor());
    let walk = Vec3::new(3.0, 0.0, 0.0);
    run(&mut scene, player, Vec3::ZERO, Some(walk), 10);
    let start = scene.position(player);
    run(&mut scene, player, Vec3::ZERO, Some(walk), 60);
    let moved = scene.position(player) - start;
    // A second at 3 m/s across, up the slope as far as that takes it.
    assert!((moved.x - 3.0).abs() < 0.06, "{moved}");
    assert!(
        (moved.y - 3.0 * 25.0f32.to_radians().tan()).abs() < 0.06,
        "{moved}"
    );
    assert!(body(&scene, player).is_on_floor());

    // Off, the part going into the slope is taken off: slower up it, by
    // less than the cosine squared, as each step's rise is kept.
    scene
        .world
        .get_mut::<CharacterBody3D>(player)
        .expect("a character")
        .constant_speed_on_slopes = false;
    let start = scene.position(player);
    run(&mut scene, player, Vec3::ZERO, Some(walk), 60);
    let slower = scene.position(player) - start;
    assert!(slower.x < 2.95, "{slower}");
}

#[test]
fn walking_down_a_slope_snaps_to_it_and_without_snap_leaves_it() {
    for (snap, stays) in [(CharacterBody3D::default().snap, true), (0.0, false)] {
        let mut scene = Scene::new();
        ramp(&mut scene, 30.0);
        let player = on_ramp(&mut scene);
        scene
            .world
            .get_mut::<CharacterBody3D>(player)
            .expect("a character")
            .snap = snap;
        run(&mut scene, player, Vec3::ZERO, None, 30);
        assert!(body(&scene, player).is_on_floor());
        // Down the slope, towards −x, at 4 m/s across: faster than a
        // step's fall keeps up with.
        let walk = Some(Vec3::new(-4.0, 0.0, 0.0));
        let mut velocity = Vec3::ZERO;
        let mut always = true;
        for _ in 0..30 {
            velocity = run(&mut scene, player, velocity, walk, 1);
            always &= body(&scene, player).is_on_floor();
        }
        assert_eq!(always, stays, "snap {snap}: on the slope every step");
    }
}

/// How much steeper than its authored angle a slope can measure: a ramp
/// turned 45° in `f32` and measured by a cast comes out a few millionths
/// either side, so a slope at the limit is tested a little past it too.
const MEASURED_STEEPER: f32 = 1e-4;

#[test]
fn a_slope_at_exactly_the_floor_angle_is_a_floor_and_a_degree_more_a_wall() {
    for degrees in [30.0f32, 45.0, 55.0] {
        for limit in [
            degrees.to_radians(),
            degrees.to_radians() - MEASURED_STEEPER,
        ] {
            let mut scene = Scene::new();
            ramp(&mut scene, degrees);
            let player = on_ramp(&mut scene);
            scene
                .world
                .get_mut::<CharacterBody3D>(player)
                .expect("a character")
                .floor_max_angle = limit;
            run(&mut scene, player, Vec3::ZERO, None, 30);
            assert!(body(&scene, player).is_on_floor(), "{degrees}° at {limit}");
            let rest = scene.position(player);
            run(&mut scene, player, Vec3::ZERO, None, 120);
            let moved = scene.position(player) - rest;
            assert!(moved.length() < 1e-3, "{degrees}° at {limit}: {moved}");
        }

        let mut scene = Scene::new();
        ramp(&mut scene, degrees + 1.0);
        let player = on_ramp(&mut scene);
        scene
            .world
            .get_mut::<CharacterBody3D>(player)
            .expect("a character")
            .floor_max_angle = degrees.to_radians();
        let start = scene.position(player);
        run(&mut scene, player, Vec3::ZERO, None, 60);
        assert!(!body(&scene, player).is_on_floor(), "{degrees}° + 1°");
        assert!((scene.position(player) - start).y < -0.5, "{degrees}° + 1°");
    }
}
