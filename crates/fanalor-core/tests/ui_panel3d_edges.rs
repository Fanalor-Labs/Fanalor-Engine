//! A UI panel's edges magnified (stage 179a): a 16 × 8-pixel panel seen 12.5
//! screen pixels a texel, a white rect on it over a white clear. The 3D
//! pass filters the texture linearly, so between a covered texel and an
//! uncovered one it blends their colours; an uncovered texel left black
//! would ring every shape in grey. The picture's straightening gives the
//! uncovered texels their neighbours' colour, so the shot stays white.
//! Skips without a GPU adapter, unless `FANALOR_REQUIRE_GPU` is set.
//!
//! Set `FANALOR_SHOT_DIR` to a folder to keep the picture.

use std::path::PathBuf;

use fanalor_core::{App, Headless, ScreenshotError};
use fanalor_ecs::World;
use fanalor_render::glam::{Vec2, Vec3};
use fanalor_render::render3d::Tonemap;
use fanalor_scene::{
    hierarchy, Camera3D, CameraClear, Projection3D, SceneId, Sprite2D, Transform3D, UiPanel3D,
    UiRect,
};

/// Set to `1`, a machine with no GPU adapter fails instead of skipping.
const REQUIRE_GPU: &str = "FANALOR_REQUIRE_GPU";
const FRAME: f32 = 1.0 / 60.0;
const WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
const SHOT: (u32, u32) = (300, 200);

fn spawn(world: &mut World) -> fanalor_ecs::Entity {
    let e = world.spawn();
    world.insert(e, SceneId::new());
    e
}

#[test]
fn a_magnified_panel_has_no_dark_fringe() {
    let mut app = App::default();
    let world = &mut app.world;
    let eye = spawn(world);
    world.insert(eye, Transform3D::from_translation(Vec3::new(0.0, 0.0, 5.0)));
    world.insert(
        eye,
        Camera3D {
            tonemap: Tonemap::None,
            clear: CameraClear::Color(WHITE),
            // 400 screen pixels a metre on a shot 200 tall.
            projection: Projection3D::orthographic(SHOT.1 as f32 / 800.0),
            ..Camera3D::default()
        },
    );
    // 0.5 × 0.25 m at 32 pixels a metre: 16 × 8 texels, 200 × 100 on the
    // shot.
    let panel = spawn(world);
    world.insert(panel, Transform3D::from_translation(Vec3::ZERO));
    world.insert(
        panel,
        UiPanel3D::new(Vec2::new(0.5, 0.25)).with_pixels_per_metre(32.0),
    );
    let block = spawn(world);
    world.insert(block, UiRect::stretched(3.0));
    world.insert(block, Sprite2D::new(WHITE));
    hierarchy::set_parent(world, block, panel).expect("parented");

    let mut session = Headless::new(app);
    session.step(1, FRAME);
    let shot = match session.screenshot(SHOT.0, SHOT.1) {
        Ok(shot) => shot,
        Err(ScreenshotError::NoDevice) => {
            assert!(
                std::env::var(REQUIRE_GPU).is_err(),
                "{REQUIRE_GPU} is set and there is no GPU adapter"
            );
            eprintln!("no GPU adapter; skipping");
            return;
        }
        Err(e) => panic!("{e}"),
    };
    if let Some(dir) = std::env::var_os("FANALOR_SHOT_DIR") {
        let path = PathBuf::from(dir).join("ui-panel3d-edges.png");
        shot.save_png(&path).expect("the picture is written");
    }
    assert_eq!(session.ui_panel_draws(), 1, "the panel was drawn");
    let mut darkest = ([255u8; 4], 0, 0);
    for y in 0..shot.height {
        for x in 0..shot.width {
            let p = shot.pixel(x, y).expect("on the picture");
            if p[..3].iter().min() < darkest.0[..3].iter().min() {
                darkest = (p, x, y);
            }
        }
    }
    let (p, x, y) = darkest;
    assert!(
        p[..3].iter().all(|&c| c >= 250),
        "a dark fringe: {p:?} at ({x}, {y})"
    );
}
