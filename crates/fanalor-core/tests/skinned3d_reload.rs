//! A skinned model whose buffer sits beside it, placed before the buffer
//! was written: its leg has no skin, and draws as the refused model's
//! stand-in. Writing the buffer and reloading it as the watch would gives
//! the placed leg its skin — the prefab reads its inverse binds from the
//! buffer — and draws the leg from it. The picture skips without a GPU
//! adapter; the skin does not.

use std::path::{Path, PathBuf};

use fanalor_assets::AssetPath;
use fanalor_core::{App, Headless, Screenshot, ScreenshotError};
use fanalor_ecs::World;
use fanalor_render::glam::Vec3;
use fanalor_render::render3d::Tonemap;
use fanalor_scene::{Camera3D, CameraClear, Environment3D, SceneId, Skin3D, Transform3D};
use fanalor_testkit::gltf::GltfBuilder;
use fanalor_testkit::scratch_root;

const WIDTH: u32 = 320;
const HEIGHT: u32 = 180;
const MODEL: &str = "models/walker.gltf";
const BUFFER: &str = "models/walker.bin";
/// The leg's unlit colour, sRGB-encoded where it is drawn.
const LEG: [u8; 3] = [231, 124, 63];

/// The walker, unlit in [`LEG`], its buffer named beside it; the
/// buffer's bytes to write later.
fn write_walker(root: &Path) -> Vec<u8> {
    let mut builder = GltfBuilder::new();
    builder.uses("KHR_materials_unlit");
    let material = builder.add_material_json(
        r#"{"name":"Leg","pbrMetallicRoughness":{"baseColorFactor":[0.8,0.2,0.05,1]},
        "extensions":{"KHR_materials_unlit":{}}}"#,
    );
    builder.add_walker(Some(material));
    std::fs::create_dir_all(root.join("models")).expect("the folder");
    std::fs::write(
        root.join(MODEL),
        builder.to_gltf_with_buffer_uri("walker.bin"),
    )
    .expect("written");
    builder.bin().to_vec()
}

/// A camera looking down −Z at the walker, placed at the origin.
fn scene(root: &Path) -> App {
    let mut app = App::default().with_asset_root(root.to_path_buf());
    let camera = app.world.spawn();
    app.world.insert(camera, SceneId::new());
    app.world.insert(
        camera,
        Transform3D::from_translation(Vec3::new(0.0, 1.0, 3.0)),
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
    app.spawn(
        &AssetPath::new(MODEL).expect("valid"),
        Transform3D::default(),
    )
    .expect("the walker spawns");
    app
}

fn shoot(session: &mut Headless, name: &str) -> Option<Screenshot> {
    let shot = match session.screenshot(WIDTH, HEIGHT) {
        Ok(shot) => shot,
        Err(ScreenshotError::NoDevice) => {
            eprintln!("no GPU adapter; skipping the picture");
            return None;
        }
        Err(e) => panic!("{e}"),
    };
    if let Some(dir) = std::env::var_os("FANALOR_SHOT_DIR") {
        shot.save_png(&PathBuf::from(dir).join(format!("{name}.png")))
            .expect("the picture is written");
    }
    Some(shot)
}

/// The pixel under `point` through the scene's 3D camera.
fn pixel_at(shot: &Screenshot, world: &World, point: Vec3) -> [u8; 4] {
    let view = fanalor_scene::camera3d::active_view(world, WIDTH as f32 / HEIGHT as f32)
        .expect("the scene has a 3D camera");
    let clip = view.view_projection() * point.extend(1.0);
    let ndc = clip / clip.w;
    let x = (ndc.x * 0.5 + 0.5) * WIDTH as f32;
    let y = (0.5 - ndc.y * 0.5) * HEIGHT as f32;
    shot.pixel(x as u32, y as u32).expect("on the picture")
}

fn is_leg(p: [u8; 4]) -> bool {
    (0..3).all(|i| p[i].abs_diff(LEG[i]) <= 3)
}

#[test]
fn a_skinned_models_buffer_written_later_skins_and_draws_the_placed_leg() {
    let root = scratch_root();
    let buffer = write_walker(&root);
    let mut session = Headless::new(scene(&root));
    session.step(1, 1.0 / 60.0);
    assert_eq!(
        session.world().query::<Skin3D>().count(),
        0,
        "no buffer, no skin"
    );
    let thigh = Vec3::new(0.0, 0.25, 0.0);
    if let Some(shot) = shoot(&mut session, "skinned3d-no-buffer") {
        let p = pixel_at(&shot, session.world(), thigh);
        assert!(!is_leg(p), "the refused model's stand-in: {p:?}");
    }

    std::fs::write(root.join(BUFFER), buffer).expect("written");
    session.reload(&AssetPath::new(BUFFER).expect("valid"));
    session.step(1, 1.0 / 60.0);
    assert_eq!(
        session.world().query::<Skin3D>().count(),
        1,
        "the placed leg is skinned"
    );
    // The meshes are read again from the buffer too, not only the prefab.
    if let Some(shot) = shoot(&mut session, "skinned3d-buffer-written") {
        let p = pixel_at(&shot, session.world(), thigh);
        assert!(is_leg(p), "the leg's pixels: {p:?}");
    }
}
