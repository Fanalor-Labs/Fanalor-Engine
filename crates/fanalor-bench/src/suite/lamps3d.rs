//! A frame lit by two point lights and four spots, all casting: a hall of
//! pillars standing still, whose sixteen shadow tiles are in the map
//! already, and with something walking past every light, whose tiles are
//! drawn again each frame.

use fanalor_assets::BuiltinMesh;
use fanalor_core::{App, Headless, ScreenshotError, WindowConfig};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec3;
use fanalor_scene::{
    Camera3D, LightShadows3D, MeshInstance3D, PointLight3D, SceneId, SpotLight3D, Transform3D,
};

use super::{assets, Bench, Outcome};
use crate::harness::{iter, measure, Config};

/// As `frame`'s: small, so less of the time is a software rasterizer's.
const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;

pub(super) fn benches() -> Vec<Bench> {
    vec![
        Bench::new("frame/headless/lamps3d-still", 65.0, |c| frame(c, false)),
        Bench::new("frame/headless/lamps3d-moving", 65.0, |c| frame(c, true)),
    ]
}

/// A screenshot of the hall a frame, one box a light moved between them
/// when `moving`.
fn frame(config: &Config, moving: bool) -> Outcome {
    let app = App::new(WindowConfig::default()).with_asset_root(assets());
    let mut session = Headless::new(app);
    let walkers = hall(session.world_mut());
    match session.screenshot(WIDTH, HEIGHT) {
        Ok(_) => {}
        Err(ScreenshotError::NoDevice) => return Outcome::Skipped("no GPU adapter".to_owned()),
        Err(e) => return Outcome::Skipped(e.to_string()),
    }
    let mut step = 0u32;
    measure(
        config,
        1,
        iter(|| {
            if moving {
                step += 1;
                let sway = (step as f32 * 0.3).sin() * 0.4;
                for (walker, home) in &walkers {
                    if let Some(at) = session.world_mut().get_mut::<Transform3D>(*walker) {
                        at.translation = *home + Vec3::new(sway, 0.0, 0.0);
                    }
                }
            }
            session.screenshot(WIDTH, HEIGHT).map(|shot| shot.width)
        }),
    )
    .into()
}

fn place(world: &mut World, at: Transform3D) -> Entity {
    let entity = world.spawn();
    world.insert(entity, SceneId::new());
    world.insert(entity, at);
    entity
}

fn cube(world: &mut World, at: Vec3, size: Vec3) -> Entity {
    let entity = place(world, Transform3D::from_translation(at).with_scale(size));
    world.insert(entity, MeshInstance3D::new(BuiltinMesh::Cube));
    entity
}

/// The hall: a floor, two hundred pillars, the six lights and a box for
/// each light to see walk, where it starts.
fn hall(world: &mut World) -> Vec<(Entity, Vec3)> {
    let shadows = Some(LightShadows3D::default());
    cube(world, Vec3::new(0.0, -0.5, 0.0), Vec3::new(60.0, 1.0, 24.0));
    for i in 0..200 {
        let at = Vec3::new(
            (i % 40) as f32 * 1.4 - 27.3,
            1.0,
            (i / 40) as f32 * 4.5 - 9.0,
        );
        cube(world, at, Vec3::new(0.3, 2.0, 0.3));
    }
    let mut walkers = Vec::new();
    for x in [-14.0, 14.0] {
        let at = Vec3::new(x, 3.0, 1.5);
        let lamp = place(world, Transform3D::from_translation(at));
        world.insert(
            lamp,
            PointLight3D {
                range: 12.0,
                shadows,
                ..PointLight3D::default()
            },
        );
        // Under it and to each side: in all six of its faces.
        for side in [
            Vec3::X,
            Vec3::NEG_X,
            Vec3::Y,
            Vec3::NEG_Y,
            Vec3::Z,
            Vec3::NEG_Z,
        ] {
            let home = at + side * 1.5;
            walkers.push((cube(world, home, Vec3::splat(0.3)), home));
        }
    }
    for x in [-21.0, -7.0, 7.0, 21.0] {
        let at = Vec3::new(x, 6.0, 0.0);
        let down = Transform3D::from_translation(at).looking_at(Vec3::new(x, 0.0, 0.0), Vec3::Z);
        let lamp = place(world, down);
        world.insert(
            lamp,
            SpotLight3D {
                range: 10.0,
                outer_angle: 35.0,
                shadows,
                ..SpotLight3D::default()
            },
        );
        let home = Vec3::new(x, 2.5, 0.0);
        walkers.push((cube(world, home, Vec3::splat(0.5)), home));
    }
    let eye = Transform3D::from_translation(Vec3::new(0.0, 14.0, 26.0));
    let camera = place(world, eye.looking_at(Vec3::ZERO, Vec3::Y));
    world.insert(camera, Camera3D::default());
    walkers
}
