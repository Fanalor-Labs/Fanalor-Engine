//! What ambient occlusion adds to a frame: a yard of pillars under the
//! ambient alone, without it, with the depth it is made from alone, and with
//! all of it.

use fanalor_assets::BuiltinMesh;
use fanalor_core::{App, Headless, ScreenshotError, WindowConfig, DEFAULT_RENDER_SETTINGS};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec3;
use fanalor_scene::{Camera3D, MeshInstance3D, SceneId, Transform3D};

use super::{Bench, Outcome};
use crate::harness::{iter, measure, Config};

/// As `frame`'s: small, so less of the time is a software rasterizer's.
const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;

pub(super) fn benches() -> Vec<Bench> {
    vec![
        Bench::new("frame/headless/occlusion3d-off", 65.0, |c| {
            frame(c, "enabled: false")
        }),
        Bench::new("frame/headless/occlusion3d-depth", 65.0, |c| {
            frame(c, "enabled: true, intensity: 0.0")
        }),
        Bench::new("frame/headless/occlusion3d-on", 65.0, |c| {
            frame(c, "enabled: true")
        }),
    ]
}

/// A screenshot of the yard a frame, its project's `ambient_occlusion` as
/// `settings` says.
fn frame(config: &Config, settings: &str) -> Outcome {
    let root = fanalor_testkit::scratch_root();
    let file = format!("(version: 1, ambient_occlusion: ({settings}))");
    if let Err(e) = std::fs::write(root.join(DEFAULT_RENDER_SETTINGS), file) {
        return Outcome::Failed(format!("the settings were not written: {e}"));
    }
    let app = App::new(WindowConfig::default()).with_asset_root(root.path());
    let mut session = Headless::new(app);
    yard(session.world_mut());
    match session.screenshot(WIDTH, HEIGHT) {
        Ok(_) => {}
        Err(ScreenshotError::NoDevice) => return Outcome::Skipped("no GPU adapter".to_owned()),
        Err(e) => return Outcome::Skipped(e.to_string()),
    }
    if (session.occlusions_drawn() == 0) != (settings == "enabled: false") {
        return Outcome::Failed("the project's settings were not drawn by".to_owned());
    }
    measure(
        config,
        1,
        iter(|| session.screenshot(WIDTH, HEIGHT).map(|shot| shot.width)),
    )
    .into()
}

fn place(world: &mut World, at: Transform3D) -> Entity {
    let entity = world.spawn();
    world.insert(entity, SceneId::new());
    world.insert(entity, at);
    entity
}

/// A floor and two hundred pillars.
fn yard(world: &mut World) {
    let mut cube = |at: Vec3, size: Vec3| {
        let entity = place(world, Transform3D::from_translation(at).with_scale(size));
        world.insert(entity, MeshInstance3D::new(BuiltinMesh::Cube));
    };
    cube(Vec3::new(0.0, -0.5, 0.0), Vec3::new(60.0, 1.0, 24.0));
    for i in 0..200 {
        let (column, row) = ((i % 40) as f32, (i / 40) as f32);
        cube(
            Vec3::new(column * 1.4 - 27.3, 1.0, row * 4.5 - 9.0),
            Vec3::new(0.3, 2.0, 0.3),
        );
    }
    let eye = Transform3D::from_translation(Vec3::new(0.0, 7.0, 16.0));
    let camera = place(world, eye.looking_at(Vec3::ZERO, Vec3::Y));
    world.insert(camera, Camera3D::default());
}
