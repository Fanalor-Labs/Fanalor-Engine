//! Worlds of walls, boxes and lamps, built in code and drawn through the
//! engine's own frame.
#![allow(dead_code)] // each test binary uses its part

use std::path::{Path, PathBuf};

use fanalor_assets::BuiltinMesh;
use fanalor_core::{App, Headless, Screenshot, ScreenshotError};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Quat, Vec3};
use fanalor_scene::{
    Camera3D, Environment3D, LightShadows3D, MeshInstance3D, PointLight3D, SceneId, SpotLight3D,
    Transform3D,
};

/// Each picture's side, in pixels.
pub const SIZE: u32 = 200;

/// An empty world under `root`'s assets, its console quiet.
pub fn empty(root: &Path) -> Headless {
    Headless::new(App::default().with_asset_root(root.to_path_buf()))
}

/// The world as it stands, in a picture kept as `name` when
/// `FANALOR_SHOT_DIR` is set; `None`, said, without a GPU adapter.
pub fn shoot(session: &mut Headless, name: &str) -> Option<Screenshot> {
    let shot = match session.screenshot(SIZE, SIZE) {
        Ok(shot) => shot,
        Err(ScreenshotError::NoDevice) if std::env::var_os("FANALOR_REQUIRE_GPU").is_none() => {
            eprintln!("no GPU adapter; skipping");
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

pub fn place(world: &mut World, at: Transform3D) -> Entity {
    let entity = world.spawn();
    world.insert(entity, SceneId::new());
    world.insert(entity, at);
    entity
}

/// A box of `size` around `at`.
pub fn cube(world: &mut World, at: Vec3, size: Vec3) -> Entity {
    let entity = place(world, Transform3D::from_translation(at).with_scale(size));
    world.insert(entity, MeshInstance3D::new(BuiltinMesh::Cube));
    entity
}

/// A wall 40 m wide and 0.2 thick facing back along `toward`, `away` from
/// the origin.
pub fn wall(world: &mut World, toward: Vec3, away: f32) -> Entity {
    let facing = Quat::from_rotation_arc(Vec3::Z, -toward);
    let entity = place(
        world,
        Transform3D::from_translation(toward * (away + 0.1))
            .with_rotation(facing)
            .with_scale(Vec3::new(40.0, 40.0, 0.2)),
    );
    world.insert(entity, MeshInstance3D::new(BuiltinMesh::Cube));
    entity
}

/// A point light at `at` reaching `range`, casting.
pub fn point(world: &mut World, at: Vec3, range: f32) -> Entity {
    let entity = place(world, Transform3D::from_translation(at));
    world.insert(
        entity,
        PointLight3D {
            range,
            energy: 20.0,
            shadows: Some(LightShadows3D::default()),
            ..PointLight3D::default()
        },
    );
    entity
}

/// A spot light at `at` looking at `target`, casting, `angle` degrees from
/// its axis to its edge.
pub fn spot(world: &mut World, (at, target): (Vec3, Vec3), angle: f32, range: f32) -> Entity {
    let up = level(target - at);
    let entity = place(
        world,
        Transform3D::from_translation(at).looking_at(target, up),
    );
    world.insert(
        entity,
        SpotLight3D {
            range,
            energy: 20.0,
            inner_angle: angle * 0.8,
            outer_angle: angle,
            shadows: Some(LightShadows3D::default()),
            ..SpotLight3D::default()
        },
    );
    entity
}

/// A camera at `at` looking at `target`, `fov` degrees high.
pub fn camera(world: &mut World, (at, target): (Vec3, Vec3), fov: f32) -> Entity {
    let up = level(target - at);
    let entity = place(
        world,
        Transform3D::from_translation(at).looking_at(target, up),
    );
    world.insert(
        entity,
        Camera3D {
            projection: fanalor_scene::Projection3D::Perspective {
                fov_y_degrees: fov,
                near: 0.1,
                far: None,
            },
            ..Camera3D::default()
        },
    );
    // Nothing but the lamps lights it: a shadow is black.
    world.insert(
        entity,
        Environment3D {
            ambient_energy: 0.0,
            ..Environment3D::default()
        },
    );
    entity
}

/// World up, or another way for what looks along it.
fn level(toward: Vec3) -> Vec3 {
    if toward.normalize().y.abs() > 0.9 {
        Vec3::Z
    } else {
        Vec3::Y
    }
}

/// Every point and spot light casts, or none does.
pub fn cast(world: &mut World, on: bool) {
    let shadows = on.then(LightShadows3D::default);
    for (_, light) in world.query_mut::<PointLight3D>() {
        light.shadows = shadows;
    }
    for (_, light) in world.query_mut::<SpotLight3D>() {
        light.shadows = shadows;
    }
}

/// The pixel `point` lands on through the world's camera.
pub fn pixel_of(world: &World, point: Vec3) -> (u32, u32) {
    let view = fanalor_scene::camera3d::active_view(world, 1.0).expect("a 3D camera");
    let clip = view.view_projection() * point.extend(1.0);
    let ndc = clip / clip.w;
    let side = SIZE as f32;
    let at = (
        ((ndc.x * 0.5 + 0.5) * side) as u32,
        ((0.5 - ndc.y * 0.5) * side) as u32,
    );
    assert!(at.0 < SIZE && at.1 < SIZE, "{point} is off the picture");
    at
}

/// The brightness of `shot` at `at`, the three channels summed.
pub fn sum(shot: &Screenshot, at: (u32, u32)) -> i32 {
    let p = shot.pixel(at.0, at.1).expect("on the picture");
    p[..3].iter().map(|c| i32::from(*c)).sum()
}

/// The largest difference of a channel between two pictures, and where.
pub fn furthest(a: &Screenshot, b: &Screenshot) -> (u8, (u32, u32)) {
    let (mut most, mut at) = (0, (0, 0));
    for (i, (x, y)) in a.rgba.iter().zip(&b.rgba).enumerate() {
        if x.abs_diff(*y) > most {
            most = x.abs_diff(*y);
            let pixel = i as u32 / 4;
            at = (pixel % a.width, pixel / a.width);
        }
    }
    (most, at)
}
