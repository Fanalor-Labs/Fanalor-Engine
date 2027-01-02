//! The quality changed while a game runs: what the renderer draws by in the
//! very next frame, the same picture on the way back, and nothing left on
//! the device. Skips without a GPU adapter, unless `FANALOR_REQUIRE_GPU=1`.
//!
//! Set `FANALOR_SHOT_DIR` to a folder to keep the pictures.

use std::path::Path;

use fanalor_assets::AssetPath;
use fanalor_render::glam::{Quat, Vec3};
use fanalor_scene::{
    DirectionalLight3D, LightShadows3D, PointLight3D, SceneId, Shadows3D, Transform3D,
};

use crate::app::headless::{Headless, Screenshot, ScreenshotError};
use crate::app::App;
use crate::GraphicsQuality::{self, High, Low, Medium};
use crate::DEFAULT_RENDER_SETTINGS;

const SIZE: (u32, u32) = (320, 180);
const SCENE: &str = "scenes/occlusion.ron";

/// The web test's room — a decal, a layered material, a lamp, a soft puff —
/// under `settings`, in a folder of its own.
fn project(settings: &str) -> fanalor_testkit::Scratch {
    let from =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../fanalor-player/web/test/fixtures/occlusion");
    let root = fanalor_testkit::scratch_root();
    for file in [
        SCENE,
        "materials/everything.material.ron",
        "materials/everything.wgsl",
        "textures/0.png",
        "textures/3.png",
        "textures/4.png",
        "textures/9.png",
    ] {
        let to = root.join(file);
        std::fs::create_dir_all(to.parent().expect("a folder")).expect("made");
        std::fs::copy(from.join(file), to).expect("copied");
    }
    write(&root, settings);
    root
}

fn write(root: &Path, settings: &str) {
    std::fs::write(
        root.join(DEFAULT_RENDER_SETTINGS),
        format!("(version: 1{settings})"),
    )
    .expect("written");
}

/// The room open, with a sun and a point light that cast, one frame in.
fn open(root: &Path) -> Headless {
    let app = App::default().with_asset_root(root);
    let scene = AssetPath::new(SCENE).expect("valid");
    let mut session = Headless::open(app, &scene).expect("the room loads");
    let world = session.world_mut();
    let sun = world.spawn();
    world.insert(sun, SceneId::new());
    world.insert(
        sun,
        Transform3D::default().with_rotation(Quat::from_rotation_x(-0.9)),
    );
    world.insert(
        sun,
        DirectionalLight3D {
            energy: 0.5,
            shadows: Some(Shadows3D::default()),
            ..DirectionalLight3D::default()
        },
    );
    let lamp = world.spawn();
    world.insert(lamp, SceneId::new());
    world.insert(
        lamp,
        Transform3D::from_translation(Vec3::new(1.5, 2.0, 2.0)),
    );
    world.insert(
        lamp,
        PointLight3D {
            energy: 2.0,
            shadows: Some(LightShadows3D::default()),
            ..PointLight3D::default()
        },
    );
    session.step(2, 1.0 / 60.0);
    session
}

/// The world as it stands at `quality`, no time passing: set before the
/// frame, drawn by it. `None`, said, without a GPU adapter.
fn shoot(session: &mut Headless, quality: GraphicsQuality, name: &str) -> Option<Screenshot> {
    session.graphics_mut().set_quality(quality);
    session.step(1, 0.0);
    let shot = match session.screenshot(SIZE.0, SIZE.1) {
        Ok(shot) => shot,
        Err(ScreenshotError::NoDevice) if std::env::var_os("FANALOR_REQUIRE_GPU").is_none() => {
            eprintln!("no GPU adapter; skipping");
            return None;
        }
        Err(e) => panic!("{quality:?}: {e}"),
    };
    if let Some(dir) = std::env::var_os("FANALOR_SHOT_DIR") {
        shot.save_png(&Path::new(&dir).join(format!("{name}.png")))
            .expect("the picture is written");
    }
    Some(shot)
}

/// What the renderer drew the last frame by: samples, anisotropy, the shadow
/// map's side and layers, whether corners are darkened.
fn drawn_by(session: &Headless) -> (u32, u32, u32, usize, bool) {
    let renderer = session.app().renderer.as_ref().expect("a frame was drawn");
    let map = renderer.shadow_map_3d().expect("the sun casts");
    (
        renderer.msaa(),
        renderer.anisotropy(),
        map.resolution(),
        map.layers(),
        renderer.ambient_occlusion().is_some(),
    )
}

/// How many pixels of `a` and `b` are apart, and by how much at most.
fn apart(a: &Screenshot, b: &Screenshot) -> (usize, u8) {
    let by = a.rgba.iter().zip(&b.rgba).map(|(a, b)| a.abs_diff(*b));
    let most = by.clone().max().unwrap_or(0);
    (by.filter(|by| *by > 0).count(), most)
}

#[test]
fn a_level_set_is_what_the_next_frame_is_drawn_by() {
    let root = project("");
    let mut session = open(&root);
    // The picture of the project's own settings, before any level was set.
    let untouched = match session.screenshot(SIZE.0, SIZE.1) {
        Ok(shot) => shot,
        Err(ScreenshotError::NoDevice) if std::env::var_os("FANALOR_REQUIRE_GPU").is_none() => {
            eprintln!("no GPU adapter; skipping");
            return;
        }
        Err(e) => panic!("{e}"),
    };
    let (samples, anisotropy, side, lamps, dark) = drawn_by(&session);
    assert_eq!((side, dark), (2048, true), "a computer's");
    // A device may have no anisotropy of 8, or no 4 samples of HDR.
    assert!(samples == 4 && anisotropy >= 1, "{samples}, {anisotropy}");

    shoot(&mut session, Low, "quality-low");
    let low = drawn_by(&session);
    assert_eq!((low.0, low.2, low.4), (1, 1024, false));
    assert!(low.1 <= 2, "{}", low.1);
    assert!(low.3 < lamps, "no layer for the lamps' shadows");

    shoot(&mut session, Medium, "quality-medium");
    let medium = drawn_by(&session);
    assert_eq!((medium.0, medium.2, medium.4), (4, 2048, false));
    assert_eq!(medium.3, lamps);

    let high = shoot(&mut session, High, "quality-high").expect("drawn");
    assert_eq!(drawn_by(&session), (samples, anisotropy, side, lamps, dark));
    assert_eq!(apart(&untouched, &high).1, 0, "to the bit");
}

#[test]
fn going_up_and_down_leaves_the_same_pictures_and_nothing_on_the_device() {
    let root = project("");
    let mut session = open(&root);
    let Some(first) = shoot(&mut session, Low, "quality-first-low") else {
        return;
    };
    let high = shoot(&mut session, High, "quality-first-high").expect("drawn");
    assert!(apart(&first, &high).1 > 8, "the levels look different");
    // What a level is drawn with is let go two frames after the last one
    // that used it.
    let settle = |session: &mut Headless, quality| {
        let mut shot = None;
        for _ in 0..4 {
            shot = shoot(session, quality, "quality-again");
        }
        let gpu = session.gpu().expect("drawn");
        (shot.expect("drawn"), gpu.live_resources().expect("counted"))
    };
    let (_, low_holds) = settle(&mut session, Low);
    let (_, high_holds) = settle(&mut session, High);
    println!("low holds {low_holds:?}\nhigh holds {high_holds:?}");
    for time in 0..6 {
        let (again, holds) = settle(&mut session, Low);
        assert_eq!(apart(&first, &again).1, 0, "low again, time {time}");
        assert_eq!(holds, low_holds, "low, time {time}");
        let (again, holds) = settle(&mut session, High);
        assert_eq!(apart(&high, &again).1, 0, "high again, time {time}");
        assert_eq!(holds, high_holds, "high, time {time}");
    }
    // And with no frame to settle in: every level, one after another.
    for quality in [Low, High, Medium, Low, Medium, High, Low, High] {
        shoot(&mut session, quality, "quality-hurried");
    }
    assert_eq!(settle(&mut session, High).1, high_holds);
    let gpu = session.gpu().expect("drawn");
    assert_eq!(gpu.uncaptured_errors(), 0);
}

#[test]
fn the_project_s_file_changed_under_a_level_is_drawn_at_it() {
    let root = project("");
    let mut session = open(&root);
    if shoot(&mut session, Low, "quality-file").is_none() {
        return;
    }
    let file = AssetPath::new(DEFAULT_RENDER_SETTINGS).expect("valid");
    let mut with = |settings: &str, quality| {
        write(&root, settings);
        session.reload(&file);
        shoot(&mut session, quality, "quality-file");
        drawn_by(&session)
    };
    let low = with(", quality: (low: (msaa: 4, shadow_resolution: 512))", Low);
    assert_eq!((low.0, low.2, low.4), (4, 512, false));
    // The project itself asks for less than the level would draw.
    let low = with(", msaa: 1, shadow_resolution: 256", Low);
    assert_eq!((low.0, low.2), (1, 256));
    // One that will not read keeps nothing of it: the defaults, at the level.
    let low = with(", msaa: 3", Low);
    assert_eq!((low.0, low.2), (1, 1024));
    let high = with("", High);
    assert_eq!((high.0, high.2, high.4), (4, 2048, true));
}
