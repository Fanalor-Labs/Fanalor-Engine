//! A surface's textures with their smaller levels through the engine's own
//! frame, headless: made for a picture a 3D surface shows, whoever loaded
//! it first, unseen by the sprite showing it too, and the project's
//! anisotropy reaching the floor. Each skips without a GPU adapter.
//!
//! Set `FANALOR_SHOT_DIR` to a folder to keep the pictures.

mod both;

use std::f32::consts::FRAC_PI_2;

use both::*;

use fanalor_assets::BuiltinMesh;
use fanalor_core::App;
use fanalor_ecs::World;
use fanalor_render::glam::{Quat, Vec2, Vec3};
use fanalor_scene::{
    Camera2D, Camera3D, MeshInstance3D, SceneId, Sprite2D, Sprite3D, SpriteAlpha3D, Transform3D,
};
use fanalor_testkit::{png_bytes_with, scratch_root, Scratch};

/// Black and white light in equal parts: 188 in sRGB.
const HALF: [f32; 3] = [0.5; 3];

/// A scratch asset root with two pictures of 256 texels a side, a one-texel
/// checker and stripes along v, each with an unlit material showing it.
fn root() -> Scratch {
    let root = scratch_root();
    let picture = |name: &str, white: fn(u32, u32) -> bool| {
        let png = png_bytes_with(256, 256, |x, y| {
            let c = if white(x, y) { 255 } else { 0 };
            [c, c, c, 255]
        });
        std::fs::write(root.join(format!("{name}.png")), png).expect("written");
        let material = format!(
            "(version: 1, domain: Surface, standard: (unlit: true, base_color_texture: \
             \"{name}.png\"))"
        );
        std::fs::write(root.join(format!("{name}.material.ron")), material).expect("written");
    };
    picture("checker", |x, y| (x + y) % 2 == 0);
    picture("stripes", |x, _| x / 4 % 2 == 0);
    root
}

fn quad(world: &mut World, transform: Transform3D, material: &str) {
    let e = world.spawn();
    world.insert(e, SceneId::new());
    world.insert(e, transform);
    world.insert(
        e,
        MeshInstance3D::new(BuiltinMesh::Plane).with_material(path(material)),
    );
}

/// 2 m across and facing the camera: 62 pixels, four texels to each.
fn facing() -> Transform3D {
    Transform3D::from_translation(Vec3::ZERO)
        .with_rotation(Quat::from_rotation_x(FRAC_PI_2))
        .with_scale(Vec3::new(2.0, 1.0, 2.0))
}

/// Both cameras, and the checker on a 2D sprite to the left of the middle.
fn with_sprite(root: &Scratch) -> App {
    let mut app = App::default().with_asset_root(&**root);
    let world = &mut app.world;
    camera_3d(world, Camera3D::default());
    camera_2d(
        world,
        Vec2::ZERO,
        Camera2D {
            priority: 1,
            ..Camera2D::new(5.0)
        },
    );
    let e = sprite(world, Vec2::new(-5.0, 0.0), 3.3, [1.0; 4]);
    world.insert(
        e,
        Sprite2D {
            texture: Some(path("checker.png")),
            ..Sprite2D::new([1.0; 4])
        },
    );
    app
}

#[test]
fn a_surface_has_its_levels_whoever_loaded_its_picture_first() {
    let root = root();
    let Some((alone, mut later)) = shoot(with_sprite(&root), "levels-sprite") else {
        return;
    };
    // Loaded by the sprite, and then shown by a surface.
    quad(later.world_mut(), facing(), "checker.material.ron");
    later.step(1, 1.0 / 60.0);
    let later = later.screenshot(WIDTH, HEIGHT).expect("a second picture");
    // Both in the first frame.
    let mut app = with_sprite(&root);
    quad(&mut app.world, facing(), "checker.material.ron");
    let (together, _) = shoot(app, "levels-together").expect("a device, as before");
    assert!(later.rgba == together.rgba, "whoever came first");

    let (cx, cy) = (WIDTH / 2, HEIGHT / 2);
    for (x, y) in [(cx, cy), (cx - 20, cy + 13), (cx + 23, cy - 21)] {
        let pixel = at(&together, x, y);
        assert!(near(pixel, HALF, 2), "the surface at {x}, {y}: {pixel:?}");
    }
    let mut noise = 0;
    for (x, y) in (35..105).flat_map(|x| (55..125).map(move |y| (x, y))) {
        let pixel = at(&together, x, y);
        assert_eq!(pixel, at(&alone, x, y), "the sprite at {x}, {y}");
        noise += usize::from(!near(pixel, HALF, 20) && !near(pixel, SKY, 3));
    }
    assert!(noise > 1000, "the sprite's own texels: {noise}");
}

#[test]
fn the_project_s_anisotropy_reaches_a_leaning_surface() {
    // How far apart the stripes are in the far part of a floor, for a
    // `default.render.ron`.
    let contrast = |settings: &str, name: &str| -> Option<u32> {
        let root = root();
        std::fs::write(root.join("default.render.ron"), settings).expect("written");
        let mut app = App::default().with_asset_root(&*root);
        let world = &mut app.world;
        camera_3d(world, Camera3D::default());
        // Under the eye and ahead of it, its stripes running away.
        let floor = Transform3D::from_translation(Vec3::new(0.0, -0.3, 0.0))
            .with_scale(Vec3::new(8.0, 1.0, 8.0));
        quad(world, floor, "stripes.material.ron");
        let (shot, _) = shoot(app, name)?;
        let row = |y| (100..220).map(move |x| (x, y));
        let sum = (100..108)
            .flat_map(row)
            .map(|(x, y)| at(&shot, x, y)[0].abs_diff(at(&shot, x + 1, y)[0]))
            .map(u32::from)
            .sum();
        Some(sum)
    };
    let Some(none) = contrast("(version: 1, anisotropy: 1)", "levels-1") else {
        return;
    };
    let usual = contrast("(version: 1)", "levels-default").expect("a device");
    let four = contrast("(version: 1, anisotropy: 4)", "levels-4").expect("a device");
    let most = contrast("(version: 1, anisotropy: 16)", "levels-16").expect("a device");
    eprintln!("contrast: none {none}, 4 {four}, 16 {most}");
    assert_eq!(usual, four, "4 where the file does not say");
    assert!(four > none * 3 / 2 && most >= four, "{none} {four} {most}");
}

/// A picture drawn once stops at its edges: what is at its foot does not
/// come in over its head, however small it is drawn.
#[test]
fn a_sprite_s_foot_does_not_show_over_its_head() {
    let root = scratch_root();
    // Clear but for an opaque red row at the bottom, and so sideways.
    let png = png_bytes_with(256, 256, |x, y| {
        [255, 0, 0, if y == 255 || x == 255 { 255 } else { 0 }]
    });
    std::fs::write(root.join("foot.png"), png).expect("written");
    for alpha in [SpriteAlpha3D::Blend, SpriteAlpha3D::Mask(0.05)] {
        let mut app = App::default().with_asset_root(&*root);
        let world = &mut app.world;
        camera_3d(world, Camera3D::default());
        let e = world.spawn();
        world.insert(e, SceneId::new());
        // 31.2 pixels a metre at the origin: 32 across, its edges off the
        // pixels' own.
        world.insert(e, Transform3D::from_translation(Vec3::new(0.01, 0.01, 0.0)));
        world.insert(
            e,
            Sprite3D {
                pixel_size: 32.0 / 31.18 / 256.0,
                ..Sprite3D::new(path("foot.png")).with_alpha(alpha)
            },
        );
        let Some((shot, _)) = shoot(app, "levels-foot") else {
            return;
        };
        let (cx, cy) = (WIDTH / 2, HEIGHT / 2);
        let drawn = |x, y| !near(at(&shot, x, y), SKY, 1);
        let foot = (cx - 12..cx + 12).any(|x| (cy + 12..cy + 20).any(|y| drawn(x, y)));
        assert!(foot, "{alpha:?}: its foot is drawn");
        for (x, y) in (cx - 20..cx + 13).flat_map(|x| (cy - 20..cy + 13).map(move |y| (x, y))) {
            assert!(!drawn(x, y), "{alpha:?}: {:?} at {x}, {y}", at(&shot, x, y));
        }
    }
}
