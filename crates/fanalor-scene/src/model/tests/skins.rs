//! A skinned model as a prefab: its mesh entity carries a `Skin3D` naming
//! its joints by path from the model's root, so each instance binds its
//! own joints.

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Mat4;
use fanalor_testkit::gltf::GltfBuilder;
use fanalor_testkit::scratch_root;

use super::registry;
use crate::keyframes::target::resolve;
use crate::prefab::{self, Prefabs};
use crate::skin3d::skin_root;
use crate::{Name, Skin3D, Transform3D};

fn named(world: &World, root: Entity, path: &str) -> Entity {
    resolve(world, root, path).unwrap_or_else(|| panic!("no {path}"))
}

#[test]
fn each_instance_of_a_skinned_model_binds_its_own_joints() {
    let root = scratch_root();
    let mut builder = GltfBuilder::new();
    builder.add_walker(None);
    std::fs::create_dir_all(root.join("models")).expect("the folder");
    std::fs::write(root.join("models/walker.gltf"), builder.to_gltf()).expect("written");
    let path = fanalor_assets::AssetPath::new("models/walker.gltf").expect("valid");

    let mut prefabs = Prefabs::new(root.to_path_buf());
    let handle = prefabs.load(&path);
    let mut world = World::new();
    let mut models = Vec::new();
    for _ in 0..2 {
        let instance = prefab::spawn(
            &mut world,
            &registry(),
            prefabs.get(handle),
            Transform3D::default(),
        )
        .expect("spawns");
        models.push(instance.root().expect("one root"));
    }

    let mut hips = Vec::new();
    for &model in &models {
        let leg = named(&world, model, "Import/Leg");
        let skin = world.get::<Skin3D>(leg).expect("the leg is skinned");
        assert_eq!(skin.root, 2);
        assert_eq!(skin.joints, ["Import/Hip", "Import/Hip/Knee"]);
        let mut down = Mat4::IDENTITY.to_cols_array();
        down[13] = -1.0;
        assert_eq!(
            skin.inverse_binds,
            vec![Mat4::IDENTITY.to_cols_array(), down]
        );
        let from = skin_root(&world, leg, skin).expect("two up");
        assert_eq!(from, model, "the model's own root");
        let knee = named(&world, from, &skin.joints[1]);
        assert_eq!(world.get::<Name>(knee).map(Name::as_str), Some("Knee"));
        hips.push(named(&world, from, &skin.joints[0]));
        assert!(world
            .get::<Skin3D>(named(&world, model, "Import/Hip"))
            .is_none());
    }
    assert_ne!(hips[0], hips[1], "each copy binds its own");
}

/// The walker written with its buffer beside it, `walker.bin`, not inside.
fn write_walker_beside(root: &std::path::Path) -> GltfBuilder {
    let mut builder = GltfBuilder::new();
    builder.add_walker(None);
    std::fs::create_dir_all(root.join("models")).expect("the folder");
    std::fs::write(
        root.join("models/walker.gltf"),
        builder.to_gltf_with_buffer_uri("walker.bin"),
    )
    .expect("written");
    builder
}

#[test]
fn a_skinned_models_buffer_written_later_gives_its_prefab_the_skin() {
    let root = scratch_root();
    let builder = write_walker_beside(&root);
    let path = fanalor_assets::AssetPath::new("models/walker.gltf").expect("valid");
    let bin = fanalor_assets::AssetPath::new("models/walker.bin").expect("valid");

    let mut prefabs = Prefabs::new(root.to_path_buf());
    let handle = prefabs.load(&path);
    let mut world = World::new();
    prefab::spawn(
        &mut world,
        &registry(),
        prefabs.get(handle),
        Transform3D::default(),
    )
    .expect("spawns");
    assert_eq!(world.query::<Skin3D>().count(), 0, "no buffer, no skin");
    assert!(prefabs.models_reading(&bin).contains(&path), "watched for");

    std::fs::write(root.join("models/walker.bin"), builder.bin()).expect("written");
    let changed = prefabs.reload(&bin);
    assert_eq!(
        changed,
        vec![path.clone()],
        "the model the buffer is read by"
    );
    prefab::sync_sources(&mut world, &registry(), &mut prefabs, &changed);
    assert_eq!(world.query::<Skin3D>().count(), 1, "the leg is skinned now");

    // A buffer no model's prefab read reads nothing again.
    let other = fanalor_assets::AssetPath::new("models/other.bin").expect("valid");
    assert!(prefabs.reload(&other).is_empty());
    assert!(prefabs.models_reading(&other).is_empty());
}
