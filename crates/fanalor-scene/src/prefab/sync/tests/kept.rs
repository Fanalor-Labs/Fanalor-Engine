//! What a sync keeps: an instance's own edits, a part it deleted, and
//! an instance saved before parts.

use super::*;

#[test]
fn what_the_instance_made_its_own_is_kept() {
    let mut made = authoring();
    let prefab = prefab_of(&made.world);
    let mut scene = World::new();
    let root = instance(&mut scene, &prefab, Vec2::ZERO);
    // The instance is green, and has a sensor the prefab does not.
    scene.insert(root, Sprite2D::new([0.0, 1.0, 0.0, 1.0]));
    scene.insert(root, crate::Sensor);
    let part = scene.get_mut::<PrefabPart>(root).expect("a part");
    part.overridden.insert("Sprite2D".to_owned());
    part.overridden.insert("Sensor".to_owned());

    made.world
        .insert(made.coin, Sprite2D::new([0.0, 0.0, 1.0, 1.0]));
    made.world.insert(
        made.coin,
        PointLight2D {
            radius: 9.0,
            ..PointLight2D::default()
        },
    );
    let edited = prefab_of(&made.world);
    let report = sync(&mut scene, &registry(), &edited, root).expect("syncs");
    assert_eq!(report.changed, 1, "the light only: {report:?}");
    assert_eq!(
        scene.get::<Sprite2D>(root).expect("s").color,
        [0.0, 1.0, 0.0, 1.0]
    );
    assert!(scene.get::<crate::Sensor>(root).is_some());
}

#[test]
fn a_part_the_file_lost_goes_and_one_the_instance_deleted_stays_gone() {
    let mut made = authoring();
    let prefab = prefab_of(&made.world);
    let mut scene = World::new();
    let root = instance(&mut scene, &prefab, Vec2::ZERO);
    let glow_record = scene
        .get::<PrefabPart>(child_named(&scene, root, "glow").expect("glow"))
        .expect("a part")
        .record;

    // Deleted from the instance and remembered as such: not spawned back.
    let glow = child_named(&scene, root, "glow").expect("glow");
    hierarchy::despawn_recursive(&mut scene, glow);
    scene
        .get_mut::<PrefabInstance>(root)
        .expect("linked")
        .removed
        .push(glow_record);
    let report = sync(&mut scene, &registry(), &prefab, root).expect("syncs");
    assert_eq!(report.spawned, 0);

    // Another instance still has it; the file drops it, and it goes.
    let other = instance(&mut scene, &prefab, Vec2::new(3.0, 0.0));
    hierarchy::despawn_recursive(&mut made.world, made.glow);
    let edited = prefab_of(&made.world);
    let report = sync(&mut scene, &registry(), &edited, other).expect("syncs");
    assert_eq!(report.despawned, 1);
    assert!(child_named(&scene, other, "glow").is_none());
}

#[test]
fn an_instance_saved_before_parts_is_adopted_without_a_change() {
    let made = authoring();
    let prefab = prefab_of(&made.world);
    let mut scene = World::new();
    let root = instance(&mut scene, &prefab, Vec2::new(2.0, 0.0));
    // As a scene from before this stage holds it: no parts, an edit or two.
    for entity in std::iter::once(root).chain(hierarchy::descendants(&scene, root)) {
        scene.remove::<PrefabPart>(entity);
    }
    scene.insert(root, Sprite2D::new([0.5, 0.5, 0.5, 1.0]));
    let extra = named(&mut scene, "mine", Vec2::ZERO);
    set_parent(&mut scene, extra, root).expect("a plain reparent");

    let report = sync(&mut scene, &registry(), &prefab, root).expect("syncs");
    assert_eq!(report.adopted, 2, "the coin and its glow");
    assert_eq!(
        (report.changed, report.spawned, report.despawned),
        (0, 0, 0)
    );
    let part = scene.get::<PrefabPart>(root).expect("adopted");
    assert!(
        part.overridden.contains("Sprite2D"),
        "its edit is now an override"
    );
    assert!(
        scene.get::<PrefabPart>(extra).is_none(),
        "its own entity stays its own"
    );
    assert_eq!(
        scene.get::<Sprite2D>(root).expect("s").color,
        [0.5, 0.5, 0.5, 1.0]
    );
}
