//! A variant of the courtyard's `crate.glb` (stage 182): written with no
//! overrides, given a collider in its own mode, following a re-export of
//! the glTF, and written by Apply from an instance — the glTF's bytes the
//! same throughout.

use std::path::Path;

use fanalor_assets::AssetPath;
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec3;
use fanalor_scene::format::{load, save};
use fanalor_scene::prefab::{self, Placement, PrefabInstance, PrefabPart, Prefabs};
use fanalor_scene::{hierarchy, Collider3D, ComponentRegistry, Name, SceneId, Transform3D};
use fanalor_testkit::Scratch;

use super::write_variant;

const CRATE: &str = "models/crate.glb";

fn path(raw: &str) -> AssetPath {
    AssetPath::new(raw).expect("a valid asset path")
}

/// A project holding the courtyard's crate, as shipped.
fn project() -> Scratch {
    let root = Scratch::new("fanalor-model-variant");
    std::fs::create_dir_all(root.join("models")).expect("a folder");
    let shipped =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../games/courtyard/assets/models/crate.glb");
    std::fs::copy(shipped, root.join(CRATE)).expect("the crate copied");
    root
}

fn glb(root: &Path) -> Vec<u8> {
    std::fs::read(root.join(CRATE)).expect("the glTF reads")
}

/// `crate.glb` with its one node, `Box`, moved to `at`: the JSON chunk
/// rewritten, padded with spaces to four bytes as the format asks, and
/// the binary chunk left as it was — what a re-export from an art tool
/// that moved the node writes.
fn moved_glb(bytes: &[u8], at: [f32; 3]) -> Vec<u8> {
    let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes"));
    let json_len = word(12) as usize;
    let json: serde_json::Value =
        serde_json::from_slice(&bytes[20..20 + json_len]).expect("the JSON chunk");
    let mut json = json;
    json["nodes"][0]["translation"] = serde_json::json!(at);
    let mut text = serde_json::to_vec(&json).expect("written");
    while !text.len().is_multiple_of(4) {
        text.push(b' ');
    }
    let rest = &bytes[20 + json_len..];
    let mut out = Vec::with_capacity(20 + text.len() + rest.len());
    out.extend_from_slice(&bytes[0..8]);
    out.extend_from_slice(&((20 + text.len() + rest.len()) as u32).to_le_bytes());
    out.extend_from_slice(&(text.len() as u32).to_le_bytes());
    out.extend_from_slice(&bytes[16..20]);
    out.extend_from_slice(&text);
    out.extend_from_slice(rest);
    out
}

fn named(world: &World, under: Entity, name: &str) -> Entity {
    std::iter::once(under)
        .chain(hierarchy::descendants(world, under))
        .find(|&e| world.get::<Name>(e).is_some_and(|n| n.as_str() == name))
        .unwrap_or_else(|| panic!("{name} under the instance"))
}

fn colliders(world: &World, root: Entity) -> usize {
    std::iter::once(root)
        .chain(hierarchy::descendants(world, root))
        .filter(|&e| world.get::<Collider3D>(e).is_some())
        .count()
}

fn overrides(world: &World) -> usize {
    world
        .query::<PrefabPart>()
        .map(|(_, part)| part.overridden.len())
        .sum()
}

/// An instance of `source` in `world`, its root at `at`.
fn instance(world: &mut World, prefabs: &mut Prefabs, source: &AssetPath, at: Vec3) -> Entity {
    let handle = prefabs.load(source);
    let placed = Transform3D::from_translation(at);
    prefab::spawn(
        world,
        &ComponentRegistry::with_defaults(),
        prefabs.get(handle),
        Placement::from(&placed),
    )
    .expect("spawned")
    .root()
    .expect("a root")
}

/// The variant opened as prefab mode opens it, `edit` given its root, its
/// overrides recorded as the editor's frame records them, and saved — then
/// read again by the store, as prefab mode's Save does.
fn edit_variant(
    root: &Path,
    prefabs: &mut Prefabs,
    variant: &AssetPath,
    edit: impl FnOnce(&mut World, Entity),
) {
    let registry = ComponentRegistry::with_defaults();
    let file = root.join(variant.as_str());
    let mut world = World::new();
    load(&file, &registry, &mut world).expect("the variant reads");
    prefab::sync_all(&mut world, &registry, prefabs);
    let top = world
        .query::<PrefabInstance>()
        .map(|(e, _)| e)
        .next()
        .expect("the model's instance is the variant's root");
    edit(&mut world, top);
    let entities: Vec<Entity> = world.query::<SceneId>().map(|(e, _)| e).collect();
    for entity in entities {
        prefab::refresh_overrides(&mut world, &registry, prefabs, entity).expect("compared");
    }
    save(&world, &registry, &file).expect("saved");
    prefabs.reload(variant);
}

#[test]
fn a_model_variant_is_written_bare_and_takes_a_collider_its_instances_follow() {
    let root = project();
    let registry = ComponentRegistry::with_defaults();
    let mut prefabs = Prefabs::new(&*root);
    let before = glb(&root);

    let variant = write_variant(&registry, &mut prefabs, &path(CRATE)).expect("written");
    assert_eq!(variant.as_str(), "models/crate Variant.prefab.ron");
    // Written as an instance of the model overriding nothing: 0 overrides.
    let mut stored = World::new();
    load(&root.join(variant.as_str()), &registry, &mut stored).expect("reads");
    assert_eq!(overrides(&stored), 0);
    let links: Vec<String> = stored
        .query::<PrefabInstance>()
        .map(|(_, l)| l.source.as_str().to_owned())
        .collect();
    assert_eq!(links, [CRATE], "its root is the model's instance");
    // A second one is numbered, never an overwrite.
    let again = write_variant(&registry, &mut prefabs, &path(CRATE)).expect("written");
    assert_eq!(again.as_str(), "models/crate Variant 1.prefab.ron");

    // An instance placed in the scene before the variant is edited.
    let mut scene = World::new();
    let placed = instance(
        &mut scene,
        &mut prefabs,
        &variant,
        Vec3::new(2.0, 0.0, -1.0),
    );
    let plain = instance(&mut scene, &mut prefabs, &path(CRATE), Vec3::ZERO);
    assert_eq!(colliders(&scene, placed), 0);

    edit_variant(&root, &mut prefabs, &variant, |world, top| {
        world.insert(top, Collider3D::cuboid(Vec3::splat(0.5)));
    });
    prefab::sync_all(&mut scene, &registry, &mut prefabs);

    assert_eq!(colliders(&scene, placed), 1, "exactly one more collider");
    assert_eq!(
        colliders(&scene, plain),
        0,
        "the model's own instance: none"
    );
    assert_eq!(
        scene.get::<Transform3D>(placed).map(|t| t.translation),
        Some(Vec3::new(2.0, 0.0, -1.0)),
        "the placement kept"
    );
    assert_eq!(glb(&root), before, "the glTF byte for byte");
}

#[test]
fn a_re_export_moving_a_node_reaches_the_variant_s_instances_with_the_collider_kept() {
    let root = project();
    let registry = ComponentRegistry::with_defaults();
    let mut prefabs = Prefabs::new(&*root);
    let variant = write_variant(&registry, &mut prefabs, &path(CRATE)).expect("written");
    edit_variant(&root, &mut prefabs, &variant, |world, top| {
        world.insert(top, Collider3D::cuboid(Vec3::splat(0.5)));
    });
    let mut scene = World::new();
    let placed = instance(&mut scene, &mut prefabs, &variant, Vec3::X);
    let node = named(&scene, placed, "Box");
    assert_eq!(
        scene.get::<Transform3D>(node).map(|t| t.translation),
        Some(Vec3::ZERO)
    );

    // The art tool moves the box up a metre and exports again.
    let moved = moved_glb(&glb(&root), [0.0, 1.0, 0.0]);
    std::fs::write(root.join(CRATE), &moved).expect("re-exported");
    let changed = prefabs.reload(&path(CRATE));
    assert!(
        changed.contains(&variant),
        "the variant read again: {changed:?}"
    );
    prefab::sync_all(&mut scene, &registry, &mut prefabs);

    let node = named(&scene, placed, "Box");
    assert_eq!(
        scene.get::<Transform3D>(node).map(|t| t.translation),
        Some(Vec3::Y),
        "the node where the file now has it"
    );
    assert_eq!(colliders(&scene, placed), 1, "the collider kept");
    assert_eq!(glb(&root), moved, "the glTF as exported");
}

#[test]
fn apply_from_a_variant_s_instance_writes_the_variant_and_never_the_gltf() {
    let root = project();
    let registry = ComponentRegistry::with_defaults();
    let mut prefabs = Prefabs::new(&*root);
    let before = glb(&root);
    let variant = write_variant(&registry, &mut prefabs, &path(CRATE)).expect("written");
    let mut scene = World::new();
    let edited = instance(&mut scene, &mut prefabs, &variant, Vec3::ZERO);
    let other = instance(&mut scene, &mut prefabs, &variant, Vec3::new(3.0, 0.0, 0.0));

    // A child of the instance moved, recorded as an override, applied.
    let node = named(&scene, edited, "Box");
    let raised = Transform3D::from_translation(Vec3::new(0.0, 0.25, 0.0));
    scene.insert(node, raised);
    prefab::refresh_overrides(&mut scene, &registry, &mut prefabs, node).expect("compared");
    assert_eq!(overrides(&scene), 1);
    let written_before = std::fs::read(root.join(variant.as_str())).expect("reads");
    prefab::apply(&mut scene, &registry, &mut prefabs, edited).expect("applied");

    let written = std::fs::read(root.join(variant.as_str())).expect("reads");
    assert_ne!(written, written_before, "the variant written");
    assert_eq!(glb(&root), before, "the glTF byte for byte");
    let other_node = named(&scene, other, "Box");
    assert_eq!(
        scene.get::<Transform3D>(other_node).map(|t| t.translation),
        Some(Vec3::new(0.0, 0.25, 0.0)),
        "the other instance follows"
    );
    assert_eq!(overrides(&scene), 0, "the instance is the variant now");
    // The variant's own override on the model, so a re-export moving
    // something else still reaches it.
    let mut stored = World::new();
    load(&root.join(variant.as_str()), &registry, &mut stored).expect("reads");
    assert_eq!(overrides(&stored), 1, "Transform3D on the Box record");
    assert_eq!(
        stored
            .query::<PrefabInstance>()
            .map(|(_, l)| l.source.as_str().to_owned())
            .collect::<Vec<_>>(),
        [CRATE],
        "still an instance of the model"
    );
}

#[test]
fn a_model_variant_s_instance_is_one_of_the_variant() {
    let root = project();
    let registry = ComponentRegistry::with_defaults();
    let mut prefabs = Prefabs::new(&*root);
    let variant = write_variant(&registry, &mut prefabs, &path(CRATE)).expect("written");
    let handle = prefabs.load(&variant);
    assert_eq!(prefabs.get(handle).base(), Some(path(CRATE)));
    let mut scene = World::new();
    let placed = instance(&mut scene, &mut prefabs, &variant, Vec3::ZERO);
    assert_eq!(
        scene
            .get::<PrefabInstance>(placed)
            .map(|l| l.source.clone()),
        Some(variant),
        "Apply on it writes the variant"
    );
}
