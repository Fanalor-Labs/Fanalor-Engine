//! The picture a 3D emitter's particles show, through the engine's own
//! frame, headless: what a `Sprite3D` beside it shows of the same file, near
//! and far, whatever filter 2D has and whoever loaded it first; a frame of
//! a sheet with nothing of the next in it. Each skips without a GPU adapter.
//!
//! Set `FANALOR_SHOT_DIR` to a folder to keep the pictures.

mod both;

use both::*;

use fanalor_core::App;
use fanalor_ecs::World;
use fanalor_render::glam::{Vec2, Vec3};
use fanalor_render::Filter;
use fanalor_scene::particles::Flipbook;
use fanalor_scene::{
    Camera2D, Camera3D, ParticleEmitter3D, SceneId, Sprite2D, Sprite3D, SpriteAlpha3D, Transform3D,
};
use fanalor_testkit::{png_bytes_with, scratch_root, Scratch};

/// A checker of one texel, 256 a side; the same eight a side; a sheet of a
/// red frame beside a green one.
fn root() -> Scratch {
    let root = scratch_root();
    let checker = |x: u32, y: u32| {
        let c = if (x + y).is_multiple_of(2) { 255 } else { 0 };
        [c, c, c, 255]
    };
    let save = |name: &str, png: Vec<u8>| std::fs::write(root.join(name), png).expect("written");
    save("fine.png", png_bytes_with(256, 256, checker));
    save("coarse.png", png_bytes_with(8, 8, checker));
    let sheet = |x, _| match x {
        0..128 => [255, 0, 0, 255],
        _ => [0, 255, 0, 255],
    };
    save("sheet.png", png_bytes_with(256, 128, sheet));
    let atlas = "(version: 1, texture: Some(\"sheet.png\"), grid: Some((cell: (128, 128), columns: 2, rows: 1)))";
    std::fs::write(root.join("sheet.atlas.ron"), atlas).expect("written");
    root
}

/// One particle that stays where it is, `size` metres across.
fn still(texture: &str, size: f32) -> ParticleEmitter3D {
    let mut emitter = ParticleEmitter3D {
        emitting: false,
        lifetime: (100.0, 100.0),
        speed: (0.0, 0.0),
        acceleration: Vec3::ZERO,
        size: (size, size),
        color_end: [1.0; 4],
        texture: Some(path(texture)),
        ..ParticleEmitter3D::default()
    };
    emitter.burst(1);
    emitter
}

fn app(root: &Scratch) -> App {
    let mut app = App::default()
        .with_asset_root(&**root)
        .with_texture_filter(Filter::Nearest);
    camera_3d(&mut app.world, Camera3D::default());
    app
}

fn put(world: &mut World) -> fanalor_ecs::Entity {
    let e = world.spawn();
    world.insert(e, SceneId::new());
    world.insert(e, Transform3D::default());
    e
}

#[test]
fn a_particle_shows_a_picture_as_a_3d_sprite_does() {
    let root = root();
    // Eight texels to a pixel, and a texel to eight.
    for (texture, texels, size) in [("fine.png", 256.0, 1.0), ("coarse.png", 8.0, 2.0)] {
        let mut flat = app(&root);
        let e = put(&mut flat.world);
        let sprite = Sprite3D {
            pixel_size: size / texels,
            ..Sprite3D::new(path(texture)).with_alpha(SpriteAlpha3D::Blend)
        };
        flat.world.insert(e, sprite);
        let Some((sprite, _)) = shoot(flat, "particle-picture-sprite") else {
            return;
        };
        let mut puff = app(&root);
        let e = put(&mut puff.world);
        puff.world.insert(e, still(texture, size));
        let (puff, _) = shoot(puff, "particle-picture").expect("a device, as before");
        let mut drawn = 0;
        for (x, y) in (0..WIDTH).flat_map(|x| (0..HEIGHT).map(move |y| (x, y))) {
            let (a, b) = (at(&sprite, x, y), at(&puff, x, y));
            let off = (0..3).map(|i| a[i].abs_diff(b[i])).max();
            assert!(off <= Some(1), "{texture} at {x}, {y}: {a:?} {b:?}");
            drawn += usize::from(!near(b, SKY, 1));
        }
        assert!(drawn > 900, "{texture}: {drawn}");
        if texture == "fine.png" {
            let middle = at(&puff, WIDTH / 2, HEIGHT / 2);
            assert!(near(middle, [0.5; 3], 2), "its levels: {middle:?}");
        }
    }
}

#[test]
fn it_has_its_levels_whoever_loaded_its_picture_first() {
    let root = root();
    let scene = || {
        let mut app = app(&root);
        let over = Camera2D {
            priority: 1,
            ..Camera2D::new(5.0)
        };
        camera_2d(&mut app.world, Vec2::ZERO, over);
        let e = sprite(&mut app.world, Vec2::new(-5.0, 0.0), 3.3, [1.0; 4]);
        let shown = Sprite2D {
            texture: Some(path("fine.png")),
            ..Sprite2D::new([1.0; 4])
        };
        app.world.insert(e, shown);
        app
    };
    let Some((_, mut later)) = shoot(scene(), "particle-levels-sprite") else {
        return;
    };
    let e = put(later.world_mut());
    later.world_mut().insert(e, still("fine.png", 1.0));
    later.step(1, 1.0 / 60.0);
    let later = later.screenshot(WIDTH, HEIGHT).expect("a second picture");
    let mut together = scene();
    let e = put(&mut together.world);
    together.world.insert(e, still("fine.png", 1.0));
    let (together, _) = shoot(together, "particle-levels").expect("a device, as before");
    assert!(later.rgba == together.rgba, "whoever came first");
    let middle = at(&later, WIDTH / 2, HEIGHT / 2);
    assert!(near(middle, [0.5; 3], 2), "{middle:?}");
}

#[test]
fn a_frame_of_a_sheet_has_nothing_of_the_next_in_it() {
    let root = root();
    let mut app = app(&root);
    let e = put(&mut app.world);
    let mut flipbook = Flipbook::new(path("sheet.atlas.ron"));
    flipbook.frames = vec![0];
    let frame = ParticleEmitter3D {
        flipbook: Some(flipbook),
        ..still("sheet.png", 0.5)
    };
    app.world.insert(e, frame);
    let Some((shot, _)) = shoot(app, "particle-frame") else {
        return;
    };
    // Sixteen pixels across, eight texels to each.
    let red = count(&shot, 0..WIDTH, 0..HEIGHT, [1.0, 0.0, 0.0]);
    assert!(red > 180, "{red}");
    for (x, y) in (0..WIDTH).flat_map(|x| (0..HEIGHT).map(move |y| (x, y))) {
        let pixel = at(&shot, x, y);
        assert!(pixel[1] < 100, "green at {x}, {y}: {pixel:?}");
    }
}
