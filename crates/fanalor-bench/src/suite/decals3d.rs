//! Decals on 3D surfaces: what a frame pays on the CPU to find which fall
//! on what, over ten thousand meshes, and a whole frame of a floor and two
//! hundred blocks under as many as a view lays.

use std::hint::black_box;

use fanalor_assets::{BuiltinMesh, Meshes};
use fanalor_core::{App, Headless, ScreenshotError, WindowConfig};
use fanalor_ecs::{Entity, World};
use fanalor_jobs::JobPool;
use fanalor_render::glam::{Affine3A, Vec3};
use fanalor_render::render3d::{View3D, MAX_DECALS};
use fanalor_scene::{
    Camera3D, Decal3D, DirectionalLight3D, DrawList3D, MeshInstance3D, SceneId, Transform3D,
};

use super::{assets, draw3d, Bench, Outcome};
use crate::harness::{iter, measure, Config};

/// As `frame`'s: small, so less of the time is a software rasterizer's.
const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;

pub(super) fn benches() -> Vec<Bench> {
    vec![
        Bench::new("decals3d/assign/64x10k", 30.0, |c| assign(c, None)),
        Bench::new("decals3d/assign-jobs/64x10k", 30.0, |c| {
            assign(c, Some(&JobPool::with_available_parallelism()))
        }),
        Bench::new("frame/headless/decals3d-none", 65.0, |c| frame(c, 0)),
        Bench::new("frame/headless/decals3d-64", 65.0, |c| frame(c, MAX_DECALS)),
    ]
}

fn place(world: &mut World, at: Transform3D) -> Entity {
    let entity = world.spawn();
    world.insert(entity, SceneId::new());
    world.insert(entity, at);
    entity
}

/// The draw list of `draw3d`'s field with sixty-four rings of 3 m in view:
/// `draw3d/cull-group/10k` and the decals' share over it.
fn assign(config: &Config, jobs: Option<&JobPool>) -> Outcome {
    let mut world = draw3d::field();
    for i in 0..MAX_DECALS {
        let at = Vec3::new(
            (i % 8) as f32 * 5.0 - 17.5,
            0.0,
            (i / 8) as f32 * -5.0 - 8.0,
        );
        let ring = place(&mut world, Transform3D::from_translation(at));
        world.insert(ring, Decal3D::ring(3.0, 0.2));
    }
    let mut meshes = Meshes::new();
    let placement = Affine3A::from_translation(Vec3::new(0.0, 4.0, 8.0));
    let view = View3D::perspective(placement, 1.0, 16.0 / 9.0, 0.1, Some(150.0));
    let mut list = DrawList3D::default();
    list.rebuild(&world, &view, &mut meshes, None, jobs);
    let (laid, sets) = (list.decals.decals.len(), list.decals.sets.masks().len());
    if laid < MAX_DECALS * 3 / 4 || sets < laid {
        return Outcome::Failed(format!("{laid} decals laid in {sets} sets"));
    }
    measure(
        config,
        1,
        iter(|| {
            list.rebuild(&world, &view, &mut meshes, None, jobs);
            black_box(list.decals.sets.masks().len())
        }),
    )
    .into()
}

/// A screenshot a frame of a floor of tiles and its blocks in the sun, with
/// `decals` rings and discs over them.
fn frame(config: &Config, decals: usize) -> Outcome {
    let app = App::new(WindowConfig::default()).with_asset_root(assets());
    let mut session = Headless::new(app);
    let world = session.world_mut();
    let mut cube = |at: Vec3, size: Vec3| {
        let entity = place(world, Transform3D::from_translation(at).with_scale(size));
        world.insert(entity, MeshInstance3D::new(BuiltinMesh::Cube));
    };
    for i in 0..100 {
        let at = Vec3::new(
            (i % 10) as f32 * 4.0 - 18.0,
            -0.5,
            (i / 10) as f32 * 4.0 - 18.0,
        );
        cube(at, Vec3::new(4.0, 1.0, 4.0));
        cube(at + Vec3::new(1.0, 1.0, 0.5), Vec3::splat(1.0));
        cube(at + Vec3::new(-1.0, 0.75, -1.0), Vec3::splat(0.5));
    }
    for i in 0..decals {
        let at = Vec3::new(
            (i % 8) as f32 * 4.0 - 14.0,
            0.0,
            (i / 8) as f32 * 4.0 - 14.0,
        );
        let entity = place(world, Transform3D::from_translation(at));
        let decal = match i % 2 {
            0 => Decal3D::ring(2.5, 0.2),
            _ => Decal3D::disc(2.0),
        };
        world.insert(
            entity,
            Decal3D {
                opacity: 0.7,
                ..decal
            },
        );
    }
    let from = Transform3D::from_translation(Vec3::new(4.0, 10.0, 6.0));
    let sun = place(world, from.looking_at(Vec3::ZERO, Vec3::Y));
    world.insert(sun, DirectionalLight3D::default());
    let eye = Transform3D::from_translation(Vec3::new(0.0, 14.0, 22.0));
    let camera = place(world, eye.looking_at(Vec3::ZERO, Vec3::Y));
    world.insert(camera, Camera3D::default());
    match session.screenshot(WIDTH, HEIGHT) {
        Ok(_) => {}
        Err(ScreenshotError::NoDevice) => return Outcome::Skipped("no GPU adapter".to_owned()),
        Err(e) => return Outcome::Skipped(e.to_string()),
    }
    measure(
        config,
        1,
        iter(|| session.screenshot(WIDTH, HEIGHT).map(|shot| shot.width)),
    )
    .into()
}
