//! The shipped 2.5D sample, `scenes/sprites3d.ron`, through the engine's
//! own frame, headless: its ring sprite cut out and shadowing the floor,
//! its coin drawn from the atlas, the 2D camera's red square on the 3D
//! screen and the HUD tag over the coin — what the web test checks in the
//! browser (crates/fanalor-player/web/test/sprites3d.mjs). Skips without a
//! GPU adapter.
//!
//! Set `FANALOR_SHOT_DIR` to a folder to keep the pictures.

use std::path::PathBuf;

use fanalor_assets::AssetPath;
use fanalor_core::{App, Headless, Screenshot, ScreenshotError};
use fanalor_ecs::{Entity, World};
use fanalor_render::glam::{Vec2, Vec3};
use fanalor_scene::{Camera3D, DirectionalLight3D, Name};

const WIDTH: u32 = 960;
const HEIGHT: u32 = 540;

fn open() -> Headless {
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let app = App::default().with_asset_root(assets);
    Headless::open(app, &AssetPath::new("scenes/sprites3d.ron").expect("valid"))
        .expect("the 2.5D sample loads")
}

fn shoot(session: &mut Headless, name: &str) -> Option<Screenshot> {
    session.step(1, 1.0 / 60.0);
    let shot = match session.screenshot(WIDTH, HEIGHT) {
        Ok(shot) => shot,
        Err(ScreenshotError::NoDevice) => {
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

fn entity(world: &World, name: &str) -> Entity {
    world
        .query::<Name>()
        .find(|(_, n)| n.as_str() == name)
        .map(|(e, _)| e)
        .unwrap_or_else(|| panic!("{name} is in the scene"))
}

/// Where `name`'s origin lands on the screenshot, through the camera.
fn pixel_of(world: &World, name: &str) -> Vec2 {
    let camera = entity(world, "Camera");
    let point: Vec3 = fanalor_scene::hierarchy::world_matrix_3d(world, entity(world, name))
        .translation
        .into();
    world
        .get::<Camera3D>(camera)
        .expect("a camera")
        .world_to_viewport(
            fanalor_scene::hierarchy::world_matrix_3d(world, camera),
            Vec2::new(WIDTH as f32, HEIGHT as f32),
            point,
        )
        .expect("in front")
}

/// Linear to the 8-bit sRGB the screenshot holds.
fn encode(linear: [f32; 3]) -> [u8; 3] {
    linear.map(|c| {
        let s = if c <= 0.003_130_8 {
            c * 12.92
        } else {
            1.055 * c.powf(1.0 / 2.4) - 0.055
        };
        (s * 255.0).round() as u8
    })
}

/// How many pixels are `colour` (within 4 a channel) and their middle.
fn find(shot: &Screenshot, colour: [u8; 3]) -> (usize, Vec2) {
    let mut count = 0;
    let mut sum = Vec2::ZERO;
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let p = shot.pixel(x, y).expect("on the picture");
            if (0..3).all(|i| (i32::from(p[i]) - i32::from(colour[i])).abs() <= 4) {
                count += 1;
                sum += Vec2::new(x as f32, y as f32);
            }
        }
    }
    (count, sum / count.max(1) as f32)
}

fn brightness(shot: &Screenshot, at: Vec2) -> i32 {
    let p = shot
        .pixel(at.x as u32, at.y as u32)
        .expect("on the picture");
    i32::from(p[0]) + i32::from(p[1]) + i32::from(p[2])
}

#[test]
fn the_sample_draws_its_sprites_its_screen_and_its_tag() {
    let mut session = open();
    let Some(shot) = shoot(&mut session, "sprites3d-scene") else {
        return;
    };
    let world = session.world();
    // The ring, unlit orange, round its place; cut out, so fewer pixels
    // than its 1.6 m square — 1.6 / (2 · 6 · tan 30°) of 540 ≈ 125 px.
    let ring_at = pixel_of(world, "Ring");
    let (ring, ring_middle) = find(&shot, encode([1.0, 0.5, 0.0]));
    assert!(
        (4_000..9_000).contains(&ring),
        "{ring} ring pixels (a filled square would be ~15 000)"
    );
    assert!(
        ring_middle.distance(ring_at) < 4.0,
        "{ring_middle} vs {ring_at}"
    );
    // Its hole shows the floor behind, not the ring.
    let hole = shot
        .pixel(ring_at.x as u32, ring_at.y as u32)
        .expect("on the picture");
    assert_ne!(&hole[..3], &encode([1.0, 0.5, 0.0])[..], "the hole");
    // The 2D camera's red square on green, on the screen behind.
    let screen_at = pixel_of(world, "Screen");
    let (red, red_middle) = find(&shot, [255, 0, 0]);
    let (green, _) = find(&shot, encode([0.1, 0.8, 0.1]));
    assert!(red > 300 && green > 10 * red, "{red} red, {green} green");
    assert!(
        red_middle.distance(screen_at) < 3.0,
        "{red_middle} vs {screen_at}"
    );
    // The tag over the coin: 120 × 24 points, its foot 40 above it.
    let coin_at = pixel_of(world, "Coin");
    let (tag, tag_middle) = find(&shot, encode([0.2, 0.9, 1.0]));
    assert!((2_700..=2_900).contains(&tag), "{tag} tag pixels");
    let want = coin_at + Vec2::new(0.0, -52.0);
    assert!(tag_middle.distance(want) <= 1.0, "{tag_middle} vs {want}");
    // Nothing missing: no magenta.
    assert_eq!(find(&shot, [255, 0, 255]).0, 0);
}

#[test]
fn the_rings_shadow_is_cut_out() {
    let mut session = open();
    let Some(on) = shoot(&mut session, "sprites3d-scene-shadow") else {
        return;
    };
    let world = session.world_mut();
    let sun = entity(world, "Sun");
    let mut light = *world.get::<DirectionalLight3D>(sun).expect("a sun");
    light.shadows = None;
    world.insert(sun, light);
    let Some(off) = shoot(&mut session, "sprites3d-scene-no-shadow") else {
        return;
    };
    let world = session.world();
    // The sun travels down and toward −Z, 60° from level: the ring's
    // middle, 1.2 m up, falls 1.2 / tan 60° behind it on the floor; its
    // band 0.3 to 0.7 m round that, its hole inside.
    let ring = fanalor_scene::hierarchy::world_matrix_3d(world, entity(world, "Ring"));
    let middle = Vec3::from(ring.translation) - Vec3::new(0.0, 1.2, 1.2 / 3f32.sqrt());
    let camera = entity(world, "Camera");
    let project = |p: Vec3| {
        world
            .get::<Camera3D>(camera)
            .expect("a camera")
            .world_to_viewport(
                fanalor_scene::hierarchy::world_matrix_3d(world, camera),
                Vec2::new(WIDTH as f32, HEIGHT as f32),
                p,
            )
            .expect("in front")
    };
    // Along X the shadow is the ring's width; the band at ±0.5 m.
    for band in [Vec3::new(0.5, 0.0, 0.0), Vec3::new(-0.5, 0.0, 0.0)] {
        let at = project(middle + band);
        let (lit, dark) = (brightness(&off, at), brightness(&on, at));
        assert!(lit - dark > 60, "under the band: {dark} vs {lit}");
    }
    let hole = project(middle);
    let (lit, seen) = (brightness(&off, hole), brightness(&on, hole));
    assert!((lit - seen).abs() <= 6, "the hole is lit: {seen} vs {lit}");
}
