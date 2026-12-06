//! What a sync changes: a file's edit reaches its instances, and only
//! that prefab's.

use super::*;

#[test]
fn a_fresh_instance_is_already_in_step() {
    let made = authoring();
    let prefab = prefab_of(&made.world);
    let mut scene = World::new();
    let root = instance(&mut scene, &prefab, Vec2::new(5.0, 0.0));
    let report = sync(&mut scene, &registry(), &prefab, root).expect("syncs");
    assert!(
        report.is_empty(),
        "the file's spaces are not a change: {report:?}"
    );
}

#[test]
fn an_edit_to_the_file_reaches_the_instance_but_not_its_placement() {
    let mut made = authoring();
    let prefab = prefab_of(&made.world);
    let mut scene = World::new();
    let root = instance(&mut scene, &prefab, Vec2::new(5.0, 0.0));

    // The file changes: the coin turns blue, the glow moves, a shine appears
    // under the coin, and the light goes.
    made.world
        .insert(made.coin, Sprite2D::new([0.0, 0.0, 1.0, 1.0]));
    made.world.remove::<PointLight2D>(made.coin);
    made.world.insert(
        made.glow,
        Transform2D::from_translation(Vec2::new(0.0, 0.4)),
    );
    let shine = named(&mut made.world, "shine", Vec2::new(0.1, 0.1));
    set_parent(&mut made.world, shine, made.coin).expect("a plain reparent");
    let edited = prefab_of(&made.world);

    let report = sync(&mut scene, &registry(), &edited, root).expect("syncs");
    assert_eq!(report.spawned, 1);
    assert_eq!(report.changed, 3, "colour, light, glow's place: {report:?}");
    assert_eq!(
        scene.get::<Sprite2D>(root).expect("sprite").color,
        [0.0, 0.0, 1.0, 1.0]
    );
    assert!(scene.get::<PointLight2D>(root).is_none());
    assert_eq!(
        scene.get::<Transform2D>(root).expect("placed").translation,
        Vec2::new(5.0, 0.0),
        "the root stays where it was put"
    );
    let glow = child_named(&scene, root, "glow").expect("still there");
    assert_eq!(
        scene.get::<Transform2D>(glow).expect("t").translation,
        Vec2::new(0.0, 0.4)
    );
    let shine = child_named(&scene, root, "shine").expect("spawned under the coin");
    let part = scene.get::<PrefabPart>(shine).expect("a part");
    assert!(part.overridden.is_empty());
    assert!(
        sync(&mut scene, &registry(), &edited, root)
            .expect("syncs")
            .is_empty(),
        "a second sync has nothing to do"
    );
}

#[test]
fn a_prefab_that_will_not_read_leaves_its_instances_alone() {
    let made = authoring();
    let prefab = prefab_of(&made.world);
    let mut scene = World::new();
    let root = instance(&mut scene, &prefab, Vec2::ZERO);
    let report = sync(&mut scene, &registry(), &Prefab::empty(), root).expect("syncs");
    assert!(report.is_empty());
    assert_eq!(hierarchy::descendants(&scene, root).len(), 1);
}

#[test]
fn sync_source_reaches_only_that_prefab_s_instances() {
    let root_dir = fanalor_testkit::scratch_root();
    let mut made = authoring();
    let write = |world: &World| {
        let file = to_scene_file(world, &registry()).expect("saves");
        crate::format::write(&file, &root_dir.join("coin.ron")).expect("writes");
    };
    write(&made.world);
    let mut prefabs = Prefabs::new(&root_dir);
    let handle = prefabs.load(&source());
    let mut scene = World::new();
    let root = instance(&mut scene, &prefabs.get(handle).clone(), Vec2::ZERO);
    let stray = named(&mut scene, "stray", Vec2::ZERO);
    scene.insert(
        stray,
        PrefabInstance::new(AssetPath::new("other.ron").expect("valid")),
    );

    made.world
        .insert(made.coin, Sprite2D::new([0.0, 0.0, 1.0, 1.0]));
    write(&made.world);
    assert!(!prefabs.reload(&source()).is_empty());
    let report = sync_source(&mut scene, &registry(), &mut prefabs, &source());
    assert_eq!(report.changed, 1);
    assert_eq!(
        scene.get::<Sprite2D>(root).expect("s").color,
        [0.0, 0.0, 1.0, 1.0]
    );
    assert!(
        scene.get::<PrefabPart>(stray).is_none(),
        "another prefab's is not touched"
    );
}
