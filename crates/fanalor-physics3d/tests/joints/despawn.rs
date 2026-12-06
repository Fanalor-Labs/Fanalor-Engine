//! An entity despawned between steps.

use super::*;

#[test]
fn an_entity_despawned_between_steps_joins_nothing() {
    let mut scene = Scene::sleepless();
    let top = scene.body(Vec3::new(0.0, 3.0, 0.0), Collider3D::sphere(0.2), 1.0);
    scene.world.insert(
        top,
        Joint3D {
            anchor_b: Vec3::new(0.0, 3.0, 0.0),
            ..Joint3D::default()
        },
    );
    let bottom = scene.body(Vec3::new(0.0, 2.0, 0.0), Collider3D::sphere(0.2), 1.0);
    let rod = Joint3D {
        b: Some(id(&scene, top)),
        anchor_b: Vec3::new(0.0, -1.0, 0.0),
        ..Joint3D::default()
    };
    scene.world.insert(bottom, rod);
    // A joint on an entity of its own, to the bottom body.
    let holder = scene.world.spawn();
    scene.world.insert(
        holder,
        Joint3D {
            a: Some(id(&scene, bottom)),
            anchor_b: Vec3::new(0.0, 2.0, 0.0),
            kind: JointKind3D::Ball {
                axis: Vec3::NEG_Y,
                cone_limit: Some(0.3),
                twist_limit: None,
            },
            ..Joint3D::default()
        },
    );
    scene.run(0.5);

    // The body the rod holds to goes: the rod joins nothing, rather than
    // holding to the world.
    scene.world.despawn(top);
    scene.world.despawn(holder);
    for _ in 0..30 {
        scene.step();
    }
    assert!(
        scene.position(bottom).y < 1.5,
        "it fell: {}",
        scene.position(bottom)
    );
    assert!(scene.physics.broken_joints().is_empty());
    // And the body itself: nothing left to step it against.
    scene.world.despawn(bottom);
    scene.run(0.5);
}
