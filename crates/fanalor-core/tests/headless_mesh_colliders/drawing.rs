//! What loads without a renderer, and what a renderer arriving later
//! draws.

use fanalor_assets::{AssetPath, MeshPath, ModelColliders};
use fanalor_core::{App, Headless, ScreenshotError};
use fanalor_render::glam::Vec3;
use fanalor_render::render3d::Tonemap;
use fanalor_scene::{Camera3D, CameraClear, Environment3D, SceneId, Transform3D};
use fanalor_testkit::scratch_root;

use crate::models::{painted_quad_gltf, place_model, FRAME, PAINT};

const WIDTH: u32 = 160;
const HEIGHT: u32 = 90;
/// Set to `1`, a machine with no GPU adapter fails the drawing test
/// instead of skipping it.
const REQUIRE_GPU: &str = "FANALOR_REQUIRE_GPU";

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
