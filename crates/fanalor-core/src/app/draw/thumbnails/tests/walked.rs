//! The dependency walk: a prefab nesting a prefab that names a model
//! with an image lists all four files, and changing the image draws
//! exactly the three thumbnails holding it again.

use std::path::Path;

use fanalor_assets::AssetPath;
use fanalor_ecs::World;
use fanalor_scene::{prefab, ComponentRegistry, MeshInstance3D, Placement, Prefabs};
use fanalor_testkit::gltf::GltfBuilder;
use fanalor_testkit::png_bytes;

use super::helpers::{assets, frame, session, sprite_prefab, write_scene};
use crate::app::draw::thumbnails::walk::walk;
use crate::app::ui_views::RecordedViews;

/// `models/quad.gltf`: a quad textured by `textures/brick.png` beside
/// it, the image `color`.
fn textured_model(assets: &Path, color: [u8; 4]) -> AssetPath {
    let mut builder = GltfBuilder::new();
    let image = builder.add_image_uri("../textures/brick.png");
    let texture = builder.add_texture(image);
    let material = builder.add_material_json(format!(
        r#"{{"pbrMetallicRoughness":{{"baseColorTexture":{{"index":{texture}}}}}}}"#
    ));
    builder.add_quad(Some(material));
    for folder in ["models", "textures"] {
        std::fs::create_dir_all(assets.join(folder)).expect("a folder");
    }
    std::fs::write(assets.join("models/quad.gltf"), builder.to_gltf()).expect("written");
    std::fs::write(assets.join("textures/brick.png"), png_bytes(4, 4, color)).expect("written");
    AssetPath::new("models/quad.gltf").expect("valid")
}

/// The inner prefab (an instance of the model) and the outer (an
/// instance of the inner), each written as the editor writes one: its
/// instance's parts spawned from their file, nested ones too.
fn nested(assets: &Path, model: &AssetPath) -> (AssetPath, AssetPath) {
    let instance = |source: &AssetPath, path: &str| {
        let mut prefabs = Prefabs::new(assets);
        let handle = prefabs.load(source);
        let mut world = World::new();
        let registry = ComponentRegistry::with_defaults();
        prefab::spawn(
            &mut world,
            &registry,
            prefabs.get(handle),
            Placement::AsAuthored,
        )
        .expect("spawned");
        let meshes = world.components::<MeshInstance3D>().map_or(0, |c| c.len());
        assert_eq!(meshes, 1, "{path} holds the model's quad");
        write_scene(assets, path, world)
    };
    let inner = instance(model, "prefabs/inner.prefab.ron");
    let outer = instance(&inner, "prefabs/outer.prefab.ron");
    (inner, outer)
}

/// The files' names, sorted: the walk's order is the order a file names
/// them in, which is not this test's business.
fn names(files: &[AssetPath]) -> Vec<&str> {
    let mut names: Vec<&str> = files.iter().map(AssetPath::as_str).collect();
    names.sort_unstable();
    names
}

#[test]
fn a_nested_prefab_walks_to_its_models_image() {
    let project = fanalor_testkit::scratch_root();
    let assets = assets(&project);
    let model = textured_model(&assets, [200, 60, 40, 255]);
    let (inner, outer) = nested(&assets, &model);

    assert_eq!(
        names(&walk(&assets, &outer)),
        [
            "models/quad.gltf",
            "prefabs/inner.prefab.ron",
            "prefabs/outer.prefab.ron",
            "textures/brick.png",
        ]
    );
    assert_eq!(
        names(&walk(&assets, &inner)),
        [
            "models/quad.gltf",
            "prefabs/inner.prefab.ron",
            "textures/brick.png"
        ]
    );
    assert_eq!(
        names(&walk(&assets, &model)),
        ["models/quad.gltf", "textures/brick.png"]
    );
}

#[test]
fn a_changed_image_draws_again_exactly_the_three_holding_it() {
    let project = fanalor_testkit::scratch_root();
    let assets = assets(&project);
    let model = textured_model(&assets, [200, 60, 40, 255]);
    let (inner, outer) = nested(&assets, &model);
    let apart = sprite_prefab(&assets, "prefabs/apart.prefab.ron", [0.2, 0.4, 1.0, 1.0]);
    let asked = [outer, inner, model, apart];
    let Some(mut session) = session(&assets) else {
        return;
    };
    let mut views = RecordedViews::default();
    for _ in 0..10 {
        frame(&mut session, &mut views, &asked);
    }
    let before = session.app().asset_thumbnails.stats();
    assert_eq!((before.drawn, before.shown), (4, 4), "{before:?}");

    std::fs::write(
        assets.join("textures/brick.png"),
        png_bytes(4, 4, [40, 200, 60, 255]),
    )
    .expect("written");
    session.reload(&AssetPath::new("textures/brick.png").expect("valid"));
    for _ in 0..10 {
        frame(&mut session, &mut views, &asked);
    }
    let after = session.app().asset_thumbnails.stats();
    assert_eq!(after.drawn - before.drawn, 3, "{after:?}");
    assert_eq!(after.read, 0, "a new key is on no file");
    assert_eq!(after.shown, 4);
}
