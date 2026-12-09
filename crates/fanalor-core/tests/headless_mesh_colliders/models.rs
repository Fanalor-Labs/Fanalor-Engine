//! The models the tests place: a mesh floor and a painted quad, written
//! with their import settings and spawned as prefab instances.

use std::path::Path;

use fanalor_assets::fanalor_gltf::Limits;
use fanalor_assets::{AssetPath, BuiltinMesh, ModelColliders, ModelImport};
use fanalor_core::App;
use fanalor_ecs::Entity;
use fanalor_scene::format::ComponentRegistry;
use fanalor_scene::prefab::{self, Prefab};
use fanalor_scene::Transform3D;
use fanalor_testkit::gltf::{primitive, GltfBuilder};
use fanalor_testkit::png_bytes;

pub const FRAME: f32 = 1.0 / 60.0;
/// The colour the textured quad's image is painted, sRGB.
pub const PAINT: [u8; 3] = [200, 100, 50];

/// A 20 m × 1 m × 20 m box whose top face is at y = `top`: the built-in
/// cube's triangles, stretched and moved.
pub fn floor_gltf(top: f32) -> String {
    let cube = BuiltinMesh::Cube.generate();
    let mut builder = GltfBuilder::new();
    let points: Vec<[f32; 3]> = cube
        .vertices
        .iter()
        .map(|v| {
            let [x, y, z] = v.position;
            [x * 20.0, y - 0.5 + top, z * 20.0]
        })
        .collect();
    let indices: Vec<u16> = cube.indices.iter().map(|&i| i as u16).collect();
    let positions = builder.add_positions(&points);
    let indices = builder.add_indices(&indices);
    let mesh = builder.add_mesh(
        "Floor",
        &[primitive(&[("POSITION", positions)], Some(indices), None)],
    );
    builder.add_node_json(format!(r#"{{"name":"Floor","mesh":{mesh}}}"#));
    builder.to_gltf()
}

/// An unlit quad facing +Z whose base colour texture — a PNG inside the
/// file — is [`PAINT`].
pub fn painted_quad_gltf() -> String {
    let mut builder = GltfBuilder::new();
    let png = png_bytes(4, 4, [PAINT[0], PAINT[1], PAINT[2], 255]);
    let image = builder.add_image_bytes(&png, "image/png");
    let texture = builder.add_texture(image);
    builder.uses("KHR_materials_unlit");
    let material = builder.add_material_json(format!(
        r#"{{"pbrMetallicRoughness":{{"baseColorTexture":{{"index":{texture}}}}},
        "extensions":{{"KHR_materials_unlit":{{}}}}}}"#
    ));
    builder.add_quad(Some(material));
    builder.to_gltf()
}

/// Writes `gltf` at `path` under `root` with import settings making
/// `colliders`, and spawns an instance of it into `app` at `at`: its
/// root.
pub fn place_model(
    app: &mut App,
    root: &Path,
    path: &str,
    gltf: &str,
    colliders: ModelColliders,
    at: Transform3D,
) -> Entity {
    let model = AssetPath::new(path).expect("valid");
    let full = root.join(path);
    std::fs::create_dir_all(full.parent().expect("a folder")).expect("folder");
    std::fs::write(&full, gltf).expect("written");
    let import = ModelImport {
        colliders,
        ..ModelImport::default()
    };
    fanalor_scene::model::write_import(root, &model, &import).expect("settings saved");
    let registry = ComponentRegistry::with_defaults();
    let outline =
        fanalor_assets::fanalor_gltf::outline(gltf.as_bytes(), &Limits::DEFAULT).expect("outlined");
    let file = fanalor_scene::model::scene_file(&model, &outline, &[], &import, &registry)
        .expect("a file");
    prefab::spawn(
        &mut app.world,
        &registry,
        &Prefab::new(file).expect("current").with_source(model),
        at,
    )
    .expect("spawns")
    .root()
    .expect("a root")
}
