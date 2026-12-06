//! 2.5D through the engine's own frame, headless: a masked `Sprite3D`'s
//! cut-out shadow, a 2D scene shown on a 3D quad — on the screen and in a
//! 3D camera's render texture drawn after the 2D one — and a camera that
//! leaves out what shows its own texture. Each skips without a GPU
//! adapter.
//!
//! Set `FANALOR_SHOT_DIR` to a folder to keep the pictures.

mod both;

use std::f32::consts::FRAC_PI_2;

use both::*;

use fanalor_assets::{AssetPath, BuiltinMesh};
use fanalor_core::App;
use fanalor_ecs::World;
use fanalor_render::glam::{Mat3, Quat, Vec2, Vec3};
use fanalor_scene::{
    Camera2D, Camera3D, CameraTarget, DirectionalLight3D, MeshInstance3D, SceneId, Shadows3D,
    Sprite2D, Sprite3D, Transform3D, UiRect,
};
use fanalor_testkit::{ring_png, scratch_root, Scratch};

const RED: [f32; 3] = [1.0, 0.0, 0.0];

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

/// A scratch asset root with the shipped unlit material, a 64 px render
/// texture `name` and, beside it, a material drawing it unlit.
fn root_with_screen(textures: &[&str]) -> Scratch {
    let root = scratch_root();
    fanalor_testkit::copy_workspace_asset(&root, "materials/unlit.material.ron");
    for name in textures {
        std::fs::write(
            root.join(format!("{name}.rendertexture.ron")),
            "(version: 1, width: 64, height: 64, nearest: true)",
        )
        .expect("the render texture");
        std::fs::write(
            root.join(format!("{name}.material.ron")),
            format!(
                "(version: 1, domain: Surface, standard: (unlit: true, base_color_texture: \
                 \"{name}.rendertexture.ron\"))"
            ),
        )
        .expect("the material");
    }
    root
}

fn path(raw: &str) -> AssetPath {
    AssetPath::new(raw).expect("a path")
}

/// A 2 m quad at `at` facing +Z, drawn with the material `material`.
fn quad(world: &mut World, at: Vec3, material: &str) {
    let e = world.spawn();
    world.insert(e, SceneId::new());
    world.insert(
        e,
        Transform3D::from_translation(at)
            .with_rotation(Quat::from_rotation_x(FRAC_PI_2))
            .with_scale(Vec3::new(2.0, 1.0, 2.0)),
    );
    world.insert(
        e,
        MeshInstance3D::new(BuiltinMesh::Plane).with_material(path(material)),
    );
}

/// A 2D camera at `at` into the render texture `texture`, over a green
/// field with a red square a tenth of its height in its middle: 2D to
/// show on a 3D surface.
fn flat_scene(world: &mut World, at: Vec2, texture: &str) {
    let camera = camera_2d(world, at, Camera2D::new(5.0));
    world.insert(camera, CameraTarget::new(path(texture)));
    sprite(world, at, 40.0, rgba(GREEN));
    sprite(world, at, 1.0, rgba(RED));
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

#[test]
fn a_2d_scenes_red_square_shows_on_a_3d_quad() {
    let root = root_with_screen(&["screen"]);
    let mut app = App::default().with_asset_root(&*root);
    let world = &mut app.world;
    // The 2D game far off to the side: what the texture camera sees.
    flat_scene(world, Vec2::new(100.0, 0.0), "screen.rendertexture.ron");
    // A 2 m quad 5 m ahead of the screen's 60° camera: 2/(2·5·tan 30°)
    // of the 180 px height, about 62 px. The red square is a tenth of the
    // 2D picture's height: about 6 px on the quad.
    camera_3d(world, Camera3D::default());
    quad(world, Vec3::ZERO, "screen.material.ron");
    let Some((shot, _)) = shoot(app, "sprite3d-2d-on-quad") else {
        return;
    };
    let (cx, cy) = (WIDTH / 2, HEIGHT / 2);
    assert!(near(at(&shot, cx, cy), RED, 3), "{:?}", at(&shot, cx, cy));
    assert!(
        near(at(&shot, cx + 20, cy + 20), GREEN, 3),
        "{:?}",
        at(&shot, cx + 20, cy + 20)
    );
    // Past the quad: the 3D camera's clear.
    assert!(near(at(&shot, cx + 60, cy), SKY, 3));
    let red = count(&shot, cx - 20..cx + 20, cy - 20..cy + 20, RED);
    assert!((9..100).contains(&red), "{red} red pixels");
}

#[test]
fn a_3d_texture_camera_draws_after_the_2d_one_it_shows() {
    let root = root_with_screen(&["screen"]);
    std::fs::write(
        root.join("room.rendertexture.ron"),
        "(version: 1, width: 64, height: 64, nearest: true)",
    )
    .expect("the render texture");
    let mut app = App::default().with_asset_root(&*root);
    let world = &mut app.world;
    flat_scene(world, Vec2::new(100.0, 0.0), "screen.rendertexture.ron");
    // At a tie a 3D camera draws first: this one, into `room`, shows the
    // 2D one's texture on its quad, so it must wait for it.
    let eye = camera_3d(world, Camera3D::default());
    world.insert(eye, CameraTarget::new(path("room.rendertexture.ron")));
    quad(world, Vec3::ZERO, "screen.material.ron");
    // The screen: `room` stretched over it by the HUD, which orders no
    // shot (a world sprite would: the 2D camera might show it).
    let monitor = world.spawn();
    world.insert(monitor, SceneId::new());
    world.insert(monitor, UiRect::stretched(0.0));
    world.insert(
        monitor,
        Sprite2D {
            texture: Some(path("room.rendertexture.ron")),
            ..Sprite2D::default()
        },
    );
    let Some((shot, _)) = shoot(app, "sprite3d-2d-in-3d-texture") else {
        return;
    };
    // The quad, about a third of `room`, shows the red square in its
    // middle.
    let (cx, cy) = (WIDTH / 2, HEIGHT / 2);
    assert!(near(at(&shot, cx, cy), RED, 3), "{:?}", at(&shot, cx, cy));
    assert!(
        near(at(&shot, cx + 20, cy + 20), GREEN, 3),
        "{:?}",
        at(&shot, cx + 20, cy + 20)
    );
    assert!(near(at(&shot, cx + 75, cy), SKY, 3));
    assert!(near(at(&shot, cx, cy + 50), SKY, 3));
}

#[test]
fn a_camera_leaves_out_what_shows_its_own_texture() {
    let root = root_with_screen(&["mirror"]);
    let mut app = App::default().with_asset_root(&*root);
    let world = &mut app.world;
    // A 3D camera into `mirror`, looking at a quad and a sprite both
    // showing `mirror`, a red cube behind them.
    let eye = camera_3d(world, Camera3D::default());
    world.insert(eye, CameraTarget::new(path("mirror.rendertexture.ron")));
    quad(world, Vec3::ZERO, "mirror.material.ron");
    let sprite3d = world.spawn();
    world.insert(sprite3d, SceneId::new());
    world.insert(
        sprite3d,
        Transform3D::from_translation(Vec3::new(0.0, 0.0, 1.0)),
    );
    world.insert(
        sprite3d,
        Sprite3D {
            pixel_size: 2.0 / 64.0,
            ..Sprite3D::new(path("mirror.rendertexture.ron"))
        },
    );
    cube(world, Vec3::new(0.0, 0.0, -4.0));
    // The screen: `mirror` on a sprite filling it.
    camera_2d(world, Vec2::ZERO, Camera2D::new(5.0));
    let monitor = sprite(world, Vec2::ZERO, 10.0, [1.0; 4]);
    world.get_mut::<Sprite2D>(monitor).expect("spawned").texture =
        Some(path("mirror.rendertexture.ron"));
    let Some((shot, _)) = shoot(app, "sprite3d-own-texture") else {
        return;
    };
    // Neither is drawn into the texture they show: the cube behind shows
    // through where they stand, and the rest is the camera's clear.
    let (cx, cy) = (WIDTH / 2, HEIGHT / 2);
    assert!(near(at(&shot, cx, cy), CUBE, 3), "{:?}", at(&shot, cx, cy));
    assert!(
        near(at(&shot, cx + 40, cy + 40), SKY, 3),
        "{:?}",
        at(&shot, cx + 40, cy + 40)
    );
}
