//! A capsule walking along the diagonal of a box floor's top face stays on
//! it (#245): it used to be pushed out through the box's bottom.

use super::*;

/// A box floor, its top at y = 0, `size` across and `thick` deep: a unit
/// cube scaled, as the editor makes one.
fn slab(scene: &mut Scene, size: Vec3) -> Entity {
    let entity = scene.spawn(Transform3D {
        scale: size,
        ..Transform3D::from_translation(Vec3::new(0.0, -size.y / 2.0, 0.0))
    });
    scene
        .world
        .insert(entity, Collider3D::cuboid(Vec3::splat(0.5)));
    entity
}

/// A capsule of the issue's size, its centre at `at`.
fn walker(scene: &mut Scene, at: Vec3, shape: ColliderShape3D) -> Entity {
    let entity = scene.spawn(Transform3D::from_translation(at));
    scene.world.insert(entity, Collider3D::new(shape));
    scene.world.insert(entity, CharacterBody3D::default());
    entity
}

const CAPSULE: ColliderShape3D = ColliderShape3D::Capsule {
    half_height: 0.9,
    radius: 0.35,
};

/// Forty ticks along `way`, speeding up to 5 m/s, gravity's tick of fall
/// added each: the lowest the character's centre went.
fn walk(scene: &mut Scene, entity: Entity, way: Vec3) -> f32 {
    let mut lowest = f32::INFINITY;
    for step in 0..40 {
        let velocity = way * 5.0_f32.min(step as f32) + Vec3::NEG_Y * 9.81 / 60.0;
        move_and_slide(&mut scene.world, &scene.physics, entity, velocity, DT)
            .expect("a character");
        lowest = lowest.min(scene.position(entity).y);
    }
    lowest
}

#[test]
fn a_capsule_walking_a_box_floors_diagonal_stays_on_it() {
    // The issue's own walk.
    let mut scene = Scene::new();
    slab(&mut scene, Vec3::new(130.0, 1.0, 100.0));
    let player = walker(&mut scene, Vec3::new(-5.98, 0.915, 4.6), CAPSULE);
    scene.step();
    let lowest = walk(
        &mut scene,
        player,
        Vec3::new(130.0, 0.0, -100.0).normalize(),
    );
    assert!(lowest > 0.85, "fell to {lowest}");
    assert!(body(&scene, player).is_on_floor());
}

#[test]
fn no_walk_on_or_across_a_box_floors_diagonal_falls_through() {
    // Square floors 1 m and 4 m thick, and the issue's oblong one: walks
    // starting on and beside the diagonal, along it and across it.
    let floors = [
        Vec3::new(32.0, 1.0, 32.0),
        Vec3::new(32.0, 4.0, 32.0),
        Vec3::new(130.0, 1.0, 100.0),
    ];
    let mut fell = Vec::new();
    for size in floors {
        let diagonal = Vec3::new(size.x, 0.0, -size.z).normalize();
        let across = Vec3::new(size.x, 0.0, size.z).normalize();
        for i in 0..40 {
            let along = (i as f32 / 40.0 - 0.5) * 0.6 * size.x.min(size.z);
            for beside in [-0.02_f32, -0.005, 0.0, 0.005, 0.02] {
                let start = diagonal * along + across * beside;
                for way in [diagonal, -diagonal, across, (diagonal + across).normalize()] {
                    let mut scene = Scene::new();
                    slab(&mut scene, size);
                    let player = walker(&mut scene, start + Vec3::Y * 0.915, CAPSULE);
                    scene.step();
                    let lowest = walk(&mut scene, player, way);
                    if lowest < 0.85 {
                        fell.push((size, start, way, lowest));
                    }
                }
            }
        }
    }
    assert!(
        fell.is_empty(),
        "{} fell: {:?}",
        fell.len(),
        &fell[..fell.len().min(5)]
    );
}
