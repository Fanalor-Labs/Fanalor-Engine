//! Landing, walking, walls, steps and the character's own model.

use super::*;
use fanalor_scene::hierarchy;

#[test]
fn a_fall_lands_a_skin_above_the_floor_and_a_walk_keeps_its_speed() {
    let mut scene = Scene::new();
    scene.floor(50.0);
    let player = character(&mut scene, Vec3::new(0.0, 2.0, 0.0));
    run(&mut scene, player, Vec3::ZERO, None, 90);
    assert!(body(&scene, player).is_on_floor());
    let skin = body(&scene, player).skin;
    // Its capsule's bottom a skin above the floor's top, within 0.1 mm.
    assert!(
        (feet(&scene, player).y - skin).abs() < 1e-4,
        "{:?}",
        feet(&scene, player)
    );

    let start = scene.position(player);
    let walk = Vec3::new(3.0, 0.0, -4.0);
    let velocity = run(&mut scene, player, Vec3::ZERO, Some(walk), 60);
    let moved = scene.position(player) - start;
    // A second at 5 m/s across the flat, within 1 %, and still on it.
    assert!((moved - walk).length() < 0.05, "{moved}");
    assert!(moved.y.abs() < 1e-4, "{moved}");
    assert!(
        velocity.y.abs() < 1e-4,
        "the fall into the floor taken off: {velocity}"
    );
}

#[test]
fn a_wall_takes_the_speed_into_it_and_a_corner_stops_it() {
    let mut scene = Scene::new();
    scene.floor(50.0);
    // A wall whose face is at x = 2, and one whose face is at z = -2.
    block(
        &mut scene,
        Vec3::new(2.5, 1.0, 0.0),
        Vec3::new(0.5, 1.0, 5.0),
        Quat::IDENTITY,
    );
    block(
        &mut scene,
        Vec3::new(0.0, 1.0, -2.5),
        Vec3::new(5.0, 1.0, 0.5),
        Quat::IDENTITY,
    );
    let player = character(&mut scene, Vec3::ZERO);
    let velocity = run(
        &mut scene,
        player,
        Vec3::ZERO,
        Some(Vec3::new(4.0, 0.0, 0.0)),
        60,
    );
    let skin = body(&scene, player).skin;
    // Against the wall, a skin off it, the walk into it gone.
    assert!((scene.position(player).x - (2.0 - RADIUS - skin)).abs() < 1e-3);
    assert!(
        velocity.x.abs() < 1e-4 && body(&scene, player).is_on_wall(),
        "{velocity}"
    );
    // Into the corner diagonally: held in it, not through either wall.
    run(
        &mut scene,
        player,
        Vec3::ZERO,
        Some(Vec3::new(3.0, 0.0, -3.0)),
        60,
    );
    let at = scene.position(player);
    assert!((at.x - (2.0 - RADIUS - skin)).abs() < 1e-3, "{at}");
    assert!((at.z - (-2.0 + RADIUS + skin)).abs() < 1e-3, "{at}");
}

#[test]
fn a_character_climbs_a_30_cm_step_and_not_a_60_cm_one() {
    for (height, climbs) in [(0.3, true), (0.6, false)] {
        let mut scene = Scene::new();
        scene.floor(50.0);
        // A ledge from x = 1 on, `height` tall.
        block(
            &mut scene,
            Vec3::new(6.0, height * 0.5, 0.0),
            Vec3::new(5.0, height * 0.5, 5.0),
            Quat::IDENTITY,
        );
        let player = character(&mut scene, Vec3::ZERO);
        run(&mut scene, player, Vec3::ZERO, None, 10);
        run(
            &mut scene,
            player,
            Vec3::ZERO,
            Some(Vec3::new(2.0, 0.0, 0.0)),
            90,
        );
        let at = feet(&scene, player);
        let skin = body(&scene, player).skin;
        if climbs {
            // On top, a skin above it, and well past its edge.
            assert!((at.y - (height + skin)).abs() < 1e-3, "{height} m: {at}");
            assert!(at.x > 2.0, "{height} m: {at}");
            assert!(body(&scene, player).is_on_floor());
        } else {
            assert!((at.y - skin).abs() < 1e-3, "{height} m: {at}");
            assert!(
                (at.x - (1.0 - RADIUS - skin)).abs() < 1e-3,
                "{height} m: {at}"
            );
        }
    }
}

#[test]
fn a_step_exactly_step_height_tall_is_climbed_and_one_2_cm_taller_is_not() {
    let step_height = CharacterBody3D::default().step_height;
    for (height, climbs) in [(step_height, true), (step_height + 0.02, false)] {
        let mut scene = Scene::new();
        scene.floor(50.0);
        block(
            &mut scene,
            Vec3::new(6.0, height * 0.5, 0.0),
            Vec3::new(5.0, height * 0.5, 5.0),
            Quat::IDENTITY,
        );
        let player = character(&mut scene, Vec3::ZERO);
        run(&mut scene, player, Vec3::ZERO, None, 10);
        run(
            &mut scene,
            player,
            Vec3::ZERO,
            Some(Vec3::new(2.0, 0.0, 0.0)),
            90,
        );
        let at = feet(&scene, player);
        let skin = body(&scene, player).skin;
        let top = if climbs { height } else { 0.0 };
        assert!((at.y - (top + skin)).abs() < 1e-3, "{height} m: {at}");
        assert_eq!(at.x > 2.0, climbs, "{height} m: {at}");
    }
}

#[test]
fn walking_off_a_drop_under_snap_stays_on_the_floor_and_off_a_metre_falls() {
    let snap = CharacterBody3D::default().snap;
    // A metre: more than the capsule rolls down over the edge before it
    // is off it.
    for (drop, stays) in [(snap * 0.8, true), (1.0, false)] {
        let mut scene = Scene::new();
        scene.floor(50.0);
        // A ledge `drop` tall the character starts on, its edge at x = 1.
        block(
            &mut scene,
            Vec3::new(-4.0, drop * 0.5, 0.0),
            Vec3::new(5.0, drop * 0.5, 5.0),
            Quat::IDENTITY,
        );
        let player = character(&mut scene, Vec3::new(0.0, drop, 0.0));
        run(&mut scene, player, Vec3::ZERO, None, 10);
        assert!(body(&scene, player).is_on_floor());
        let walk = Some(Vec3::new(3.0, 0.0, 0.0));
        let mut velocity = Vec3::ZERO;
        let mut always = true;
        for _ in 0..40 {
            velocity = run(&mut scene, player, velocity, walk, 1);
            always &= body(&scene, player).is_on_floor();
        }
        let at = feet(&scene, player);
        assert!(at.x > 2.0, "{drop} m: {at}");
        assert_eq!(always, stays, "{drop} m: on the floor every step");
        if stays {
            let skin = body(&scene, player).skin;
            assert!((at.y - skin).abs() < 1e-3, "{drop} m: {at}");
        }
    }
}

#[test]
fn a_jump_ends_on_a_ceiling() {
    let mut scene = Scene::new();
    scene.floor(50.0);
    // A ceiling 2.5 m up.
    block(
        &mut scene,
        Vec3::new(0.0, 3.0, 0.0),
        Vec3::new(5.0, 0.5, 5.0),
        Quat::IDENTITY,
    );
    let player = character(&mut scene, Vec3::ZERO);
    run(&mut scene, player, Vec3::ZERO, None, 5);
    let velocity = run(&mut scene, player, Vec3::new(0.0, 8.0, 0.0), None, 10);
    assert!(velocity.y <= 0.0, "the ceiling took the rise: {velocity}");
    assert!(
        feet(&scene, player).y + 2.0 * HALF_HEIGHT <= 2.5,
        "{:?}",
        feet(&scene, player)
    );
}

#[test]
fn the_characters_own_model_colliders_never_block_it() {
    let mut scene = Scene::new();
    scene.floor(50.0);
    let player = character(&mut scene, Vec3::ZERO);
    // A model under it whose generated collider pokes out in front of it,
    // as a held sword or a backpack would.
    let model = scene.spawn(Transform3D::from_translation(Vec3::new(0.5, 0.0, 0.0)));
    scene
        .world
        .insert(model, Collider3D::cuboid(Vec3::new(0.3, 0.3, 0.3)));
    hierarchy::set_parent(&mut scene.world, model, player).expect("its model");
    run(&mut scene, player, Vec3::ZERO, None, 5);
    let start = scene.position(player);
    run(
        &mut scene,
        player,
        Vec3::ZERO,
        Some(Vec3::new(2.0, 0.0, 0.0)),
        30,
    );
    let moved = scene.position(player) - start;
    // Half a second at 2 m/s: the model's collider is the character's.
    assert!((moved.x - 1.0).abs() < 0.02, "{moved}");
    assert_eq!(
        fanalor_physics3d::colliders::owner::of(&scene.world, model),
        Some(player)
    );
}

#[test]
fn something_without_a_character_or_a_convex_collider_is_not_moved() {
    let mut scene = Scene::new();
    let plain = scene.spawn(Transform3D::default());
    scene.world.insert(plain, Collider3D::sphere(0.5));
    assert!(move_and_slide(&mut scene.world, &scene.physics, plain, Vec3::X, DT).is_none());
    let meshy = character(&mut scene, Vec3::ZERO);
    scene.world.insert(
        meshy,
        Collider3D::new(ColliderShape3D::Mesh {
            mesh: fanalor_assets::MeshPath::Builtin(fanalor_assets::BuiltinMesh::Cube),
            convex: false,
        }),
    );
    assert!(move_and_slide(&mut scene.world, &scene.physics, meshy, Vec3::X, DT).is_none());
    assert_eq!(scene.position(meshy).x, 0.0);
}
