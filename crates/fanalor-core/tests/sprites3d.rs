//! A `Sprite3D` through the engine's own frame, headless: a masked
//! sprite's cut-out shadow. Skips without a GPU adapter. 2D on a 3D
//! surface is in `surfaces3d_2d.rs`.
//!
//! Set `FANALOR_SHOT_DIR` to a folder to keep the pictures.

mod both;

use std::f32::consts::FRAC_PI_2;

use both::*;

use fanalor_assets::BuiltinMesh;
use fanalor_core::App;
use fanalor_render::glam::{Mat3, Quat, Vec2, Vec3};
use fanalor_scene::{
    Camera3D, DirectionalLight3D, MeshInstance3D, SceneId, Shadows3D, Sprite3D, Transform3D,
};
use fanalor_testkit::{ring_png, scratch_root};

/// A placement at `eye` looking at `at`, the world's Y up.
fn looking(eye: Vec3, at: Vec3) -> Transform3D {
    let back = (eye - at).normalize();
    let right = Vec3::Y.cross(back).normalize();
    let rotation = Quat::from_mat3(&Mat3::from_cols(right, back.cross(right), back));
    Transform3D::from_translation(eye).with_rotation(rotation)
}

/// The screenshot's pixel `point` lands on through `camera` at `placement`.
fn pixel(camera: Camera3D, placement: &Transform3D, point: Vec3) -> (u32, u32) {
    let size = Vec2::new(WIDTH as f32, HEIGHT as f32);
    let p = camera
        .world_to_viewport(placement.matrix(), size, point)
        .expect("in front of the camera");
    (p.x as u32, p.y as u32)
}

fn brightness(p: [u8; 4]) -> i32 {
    i32::from(p[0]) + i32::from(p[1]) + i32::from(p[2])
}

#[test]
fn a_masked_sprite_casts_a_cut_out_shadow() {
    let root = scratch_root();
    // 32 texels: clear inside 6 of the middle and past 14.
    std::fs::write(root.join("ring.png"), ring_png(32, 6.0, 14.0)).expect("the picture");
    let eye = looking(Vec3::new(0.0, 3.0, 5.0), Vec3::ZERO);
    let camera = Camera3D {
        tonemap: fanalor_render::render3d::Tonemap::None,
        ..Camera3D::default()
    };
    let mut shots = Vec::new();
    for (shadows, name) in [(true, "sprite3d-shadow"), (false, "sprite3d-no-shadow")] {
        let mut app = App::default().with_asset_root(&*root);
        let world = &mut app.world;
        let e = camera_3d(world, camera);
        world.insert(e, eye);
        // The sun straight down; a grey floor; a 3 m ring lying flat 2 m
        // above it, out of the camera's sight of its shadow.
        let sun = world.spawn();
        world.insert(sun, SceneId::new());
        world.insert(
            sun,
            Transform3D::from_translation(Vec3::new(0.0, 8.0, 0.0))
                .with_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
        );
        world.insert(
            sun,
            DirectionalLight3D {
                energy: 2.0,
                shadows: shadows.then(Shadows3D::default),
                ..DirectionalLight3D::default()
            },
        );
        let floor = world.spawn();
        world.insert(floor, SceneId::new());
        world.insert(
            floor,
            Transform3D::from_translation(Vec3::ZERO).with_scale(Vec3::new(10.0, 1.0, 10.0)),
        );
        world.insert(
            floor,
            MeshInstance3D {
                color: [0.6, 0.6, 0.6, 1.0],
                ..MeshInstance3D::new(BuiltinMesh::Plane)
            },
        );
        let ring = world.spawn();
        world.insert(ring, SceneId::new());
        world.insert(
            ring,
            Transform3D::from_translation(Vec3::new(0.0, 2.0, 0.0))
                .with_rotation(Quat::from_rotation_x(-FRAC_PI_2)),
        );
        world.insert(
            ring,
            Sprite3D {
                pixel_size: 3.0 / 32.0,
                ..Sprite3D::new(path("ring.png"))
            },
        );
        let Some((shot, _)) = shoot(app, name) else {
            return;
        };
        shots.push(shot);
    }
    let (on, off) = (&shots[0], &shots[1]);
    // The ring's band is 0.56 to 1.31 m from its middle; its quad 1.5 m.
    let probe = |point: Vec3| {
        let (x, y) = pixel(camera, &eye, point);
        (brightness(at(on, x, y)), brightness(at(off, x, y)))
    };
    for band in [
        Vec3::new(0.94, 0.0, 0.0),
        Vec3::new(-0.94, 0.0, 0.0),
        Vec3::new(0.0, 0.0, 0.94),
        Vec3::new(0.0, 0.0, -0.94),
    ] {
        let (lit, unshadowed) = probe(band);
        assert!(
            lit + 60 < unshadowed,
            "under the band {band}: {lit} vs {unshadowed}"
        );
    }
    // The hole, the clear corner of the quad and past it: lit as without
    // shadows.
    for clear in [
        Vec3::ZERO,
        Vec3::new(1.25, 0.0, 1.25),
        Vec3::new(-1.25, 0.0, -1.25),
        Vec3::new(2.2, 0.0, 0.0),
    ] {
        let (lit, unshadowed) = probe(clear);
        assert!(
            (lit - unshadowed).abs() <= 6,
            "{clear} is lit: {lit} vs {unshadowed}"
        );
    }
}
