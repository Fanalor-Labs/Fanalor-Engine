//! Pushing crates: a heavier one moves less.

use super::*;

/// How far a crate of `mass` kilograms moves in two seconds of a character
/// walking into it at 2 m/s with a 300 N push.
fn pushed(mass: f32) -> f32 {
    let mut scene = Scene::new();
    scene.floor(50.0);
    let crate_ = scene.body(
        Vec3::new(1.5, 0.5, 0.0),
        Collider3D::cuboid(Vec3::splat(0.5)),
        mass,
    );
    let player = character(&mut scene, Vec3::ZERO);
    scene
        .world
        .get_mut::<CharacterBody3D>(player)
        .expect("a character")
        .push_force = 300.0;
    run(&mut scene, player, Vec3::ZERO, None, 30);
    let start = scene.position(crate_);
    run(
        &mut scene,
        player,
        Vec3::ZERO,
        Some(Vec3::new(2.0, 0.0, 0.0)),
        120,
    );
    let moved = scene.position(crate_) - start;
    let skin = body(&scene, player).skin;
    // Never into the crate: the character a skin off its face, or further.
    let gap = scene.position(crate_).x - 0.5 - (scene.position(player).x + RADIUS);
    assert!(
        gap > skin - 1e-3,
        "{mass} kg: the character in the crate by {gap}"
    );
    assert!(moved.z.abs() < 0.05, "{mass} kg pushed sideways: {moved}");
    moved.x
}

#[test]
fn a_character_pushes_a_crate_and_a_heavier_one_moves_less() {
    let light = pushed(10.0);
    let heavy = pushed(40.0);
    // Friction 0.6 holds a 40 kg crate with 235 N; 300 N moves it, slowly.
    assert!(light > 2.0, "a 10 kg crate pushed {light} m");
    assert!(heavy > 0.05, "a 40 kg crate pushed {heavy} m");
    assert!(heavy < light * 0.75, "40 kg: {heavy} m, 10 kg: {light} m");
}

#[test]
fn without_a_push_force_a_crate_is_a_wall() {
    let mut scene = Scene::new();
    scene.floor(50.0);
    let crate_ = scene.body(
        Vec3::new(1.5, 0.5, 0.0),
        Collider3D::cuboid(Vec3::splat(0.5)),
        10.0,
    );
    let player = character(&mut scene, Vec3::ZERO);
    run(&mut scene, player, Vec3::ZERO, None, 30);
    let start = scene.position(crate_);
    run(
        &mut scene,
        player,
        Vec3::ZERO,
        Some(Vec3::new(2.0, 0.0, 0.0)),
        60,
    );
    assert!((scene.position(crate_) - start).length() < 1e-3);
}

#[test]
fn a_crate_despawned_mid_push_is_skipped() {
    let mut scene = Scene::new();
    scene.floor(50.0);
    let crate_ = scene.body(
        Vec3::new(1.5, 0.5, 0.0),
        Collider3D::cuboid(Vec3::splat(0.5)),
        10.0,
    );
    let player = character(&mut scene, Vec3::ZERO);
    scene
        .world
        .get_mut::<CharacterBody3D>(player)
        .expect("a character")
        .push_force = 300.0;
    run(
        &mut scene,
        player,
        Vec3::ZERO,
        Some(Vec3::new(2.0, 0.0, 0.0)),
        30,
    );
    scene.world.despawn(crate_);
    let start = scene.position(player).x;
    run(
        &mut scene,
        player,
        Vec3::ZERO,
        Some(Vec3::new(2.0, 0.0, 0.0)),
        30,
    );
    assert!((scene.position(player).x - start - 1.0).abs() < 0.02);
}
