//! Stage 166: a model's mesh colliders on a headless server. Without a
//! renderer the models mesh colliders name load — their triangles and
//! materials, their images waiting — and only those; a renderer arriving
//! later uploads the images without touching the meshes. Every test but
//! the last needs no GPU; the last skips without an adapter unless
//! `FANALOR_REQUIRE_GPU=1` asks for one, as CI's lavapipe step does.
//!
//! Acceptance 2, stage 149's convex crate landing headless, is
//! `physics3d.rs`'s `acceptance_7_a_model_with_convex_colliders_lands_on_a_floor`,
//! which no longer asks for an adapter.

use std::path::Path;

use fanalor_assets::fanalor_gltf::Limits;
use fanalor_assets::{AssetPath, BuiltinMesh, MeshPath, ModelColliders, ModelImport};
use fanalor_core::{App, Headless, ScreenshotError};
use fanalor_ecs::Entity;
use fanalor_render::glam::Vec3;
use fanalor_render::render3d::Tonemap;
use fanalor_scene::format::ComponentRegistry;
use fanalor_scene::prefab::{self, Prefab};
use fanalor_scene::{
    Camera3D, CameraClear, Collider3D, Environment3D, RigidBody3D, SceneId, Transform3D,
};
use fanalor_testkit::gltf::{primitive, GltfBuilder};
use fanalor_testkit::{png_bytes, scratch_root};

const FRAME: f32 = 1.0 / 60.0;
const WIDTH: u32 = 160;
const HEIGHT: u32 = 90;
/// Set to `1`, a machine with no GPU adapter fails the drawing test
/// instead of skipping it.
const REQUIRE_GPU: &str = "FANALOR_REQUIRE_GPU";
/// The colour the textured quad's image is painted, sRGB.
const PAINT: [u8; 3] = [200, 100, 50];

/// A 20 m × 1 m × 20 m box whose top face is at y = `top`: the built-in
/// cube's triangles, stretched and moved.
fn floor_gltf(top: f32) -> String {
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
fn painted_quad_gltf() -> String {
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
fn place_model(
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

/// A dynamic ball of radius 0.5 m, its centre `height` m up.
fn drop_ball(app: &mut App, height: f32) -> Entity {
    let ball = app.world.spawn();
    app.world.insert(ball, SceneId::new());
    app.world.insert(
        ball,
        Transform3D::from_translation(Vec3::new(0.0, height, 0.0)),
    );
    app.world.insert(ball, Collider3D::sphere(0.5));
    app.world.insert(ball, RigidBody3D::new_dynamic(1.0));
    ball
}

/// The height of `entity`'s transform.
fn height_of(session: &Headless, entity: Entity) -> f32 {
    session
        .world()
        .get::<Transform3D>(entity)
        .expect("a transform")
        .translation
        .y
}

#[test]
fn acceptance_1_a_ball_rests_on_a_mesh_floor_headless() {
    fanalor_core::logging::init(false);
    let root = scratch_root();
    let mut app = App::default().with_asset_root(root.path());
    app.gravity_3d = Vec3::new(0.0, -9.81, 0.0);
    place_model(
        &mut app,
        root.path(),
        "models/floor.gltf",
        &floor_gltf(0.0),
        ModelColliders::Mesh,
        Transform3D::default(),
    );
    let ball = drop_ball(&mut app, 2.0);
    let mut session = Headless::new(app);
    session.take_logs();

    session.step(120, FRAME);

    let y = height_of(&session, ball);
    assert!((y - 0.5).abs() < 0.02, "the ball rests at y = {y}");
    let refused = session
        .take_logs()
        .into_iter()
        .filter(|line| line.message.contains("does not collide"))
        .count();
    assert_eq!(refused, 0, "\"does not collide\" lines");
}

#[test]
fn a_mesh_floor_saved_again_headless_drops_the_ball_onto_it() {
    let root = scratch_root();
    let mut app = App::default().with_asset_root(root.path());
    app.gravity_3d = Vec3::new(0.0, -9.81, 0.0);
    place_model(
        &mut app,
        root.path(),
        "models/lowered.gltf",
        &floor_gltf(0.0),
        ModelColliders::Mesh,
        Transform3D::default(),
    );
    let ball = drop_ball(&mut app, 2.0);
    let mut session = Headless::new(app);
    session.step(120, FRAME);
    assert!((height_of(&session, ball) - 0.5).abs() < 0.02);

    // The floor's file saved a metre lower, with no renderer to reload
    // its images: its triangles are read again, and the ball falls onto
    // them.
    std::fs::write(root.join("models/lowered.gltf"), floor_gltf(-1.0)).expect("written");
    session.reload(&AssetPath::new("models/lowered.gltf").expect("valid"));
    session.step(120, FRAME);

    let y = height_of(&session, ball);
    assert!((y + 0.5).abs() < 0.02, "the ball rests at y = {y}");
}

#[test]
fn acceptance_3_only_the_model_a_mesh_collider_names_loads_headless() {
    let root = scratch_root();
    let mut app = App::default().with_asset_root(root.path());
    place_model(
        &mut app,
        root.path(),
        "models/drawn.gltf",
        &painted_quad_gltf(),
        ModelColliders::None,
        Transform3D::from_translation(Vec3::new(3.0, 0.0, 0.0)),
    );
    place_model(
        &mut app,
        root.path(),
        "models/solid.gltf",
        &painted_quad_gltf(),
        ModelColliders::Mesh,
        Transform3D::default(),
    );
    let mut session = Headless::new(app);

    session.step(10, FRAME);

    let models = session.models().expect("a model loaded");
    assert_eq!(models.len(), 1, "models loaded headless");
    let solid = AssetPath::new("models/solid.gltf").expect("valid");
    let drawn = AssetPath::new("models/drawn.gltf").expect("valid");
    assert!(models.by_path_handle(&solid).is_some(), "the collider's");
    assert!(models.by_path_handle(&drawn).is_none(), "the drawn one's");
    assert!(models.awaits_images(&solid), "its image waits for a device");
    let asset = models
        .get(models.by_path_handle(&solid).expect("loaded"))
        .expect("current");
    assert!(asset.images.is_empty(), "no image uploaded");
    assert_eq!(asset.materials.len(), 1, "its material is CPU data");
}

#[test]
fn acceptance_4_a_renderer_arriving_later_draws_the_model_textured() {
    let root = scratch_root();
    let mut app = App::default().with_asset_root(root.path());
    let camera = app.world.spawn();
    app.world.insert(camera, SceneId::new());
    app.world.insert(
        camera,
        Transform3D::from_translation(Vec3::new(0.0, 0.0, 2.0)),
    );
    app.world.insert(
        camera,
        Camera3D {
            tonemap: Tonemap::None,
            clear: CameraClear::Color([0.0, 0.0, 0.0, 1.0]),
            ..Camera3D::default()
        },
    );
    app.world
        .insert(camera, Environment3D::with_ambient([0.0; 3]));
    place_model(
        &mut app,
        root.path(),
        "models/solid.gltf",
        &painted_quad_gltf(),
        ModelColliders::Mesh,
        Transform3D::default(),
    );
    let mut session = Headless::new(app);
    session.step(10, FRAME);
    let solid = AssetPath::new("models/solid.gltf").expect("valid");
    let part = MeshPath::File(AssetPath::new("models/solid.gltf#Mesh0/Primitive0").expect("valid"));
    let before = session
        .meshes()
        .and_then(|meshes| meshes.revision_of(&part))
        .expect("the collider's mesh is loaded headless");
    assert!(session.models().expect("loaded").awaits_images(&solid));

    let shot = match session.screenshot(WIDTH, HEIGHT) {
        Ok(shot) => shot,
        Err(ScreenshotError::NoDevice) => {
            assert!(
                !std::env::var(REQUIRE_GPU).is_ok_and(|value| value == "1"),
                "no GPU adapter, and {REQUIRE_GPU} asks for one"
            );
            eprintln!("no GPU adapter; skipping");
            return;
        }
        Err(e) => panic!("{e}"),
    };

    let after = session
        .meshes()
        .and_then(|meshes| meshes.revision_of(&part))
        .expect("still loaded");
    assert_eq!(after, before, "the mesh revision");
    let models = session.models().expect("loaded");
    assert!(!models.awaits_images(&solid), "its image is uploaded");
    assert_eq!(models.len(), 1, "the same model, not read twice");
    // The quad fills the middle of the picture: 9 × 9 pixels there, every
    // one the image's colour (±2) and none the magenta of a missing
    // texture or mesh.
    let mut magenta = 0;
    for y in HEIGHT / 2 - 4..=HEIGHT / 2 + 4 {
        for x in WIDTH / 2 - 4..=WIDTH / 2 + 4 {
            let p = shot.pixel(x, y).expect("on the picture");
            if p[0] > 200 && p[1] < 60 && p[2] > 200 {
                magenta += 1;
            }
            assert!(
                (0..3).all(|i| p[i].abs_diff(PAINT[i]) <= 2),
                "({x}, {y}) is {p:?}, the image's {PAINT:?}"
            );
        }
    }
    assert_eq!(magenta, 0, "magenta pixels at the model's centre");
}
