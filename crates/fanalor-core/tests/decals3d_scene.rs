//! The shipped decal sample, `scenes/decals3d.ron`, through the engine's own
//! frame, headless: the area's ring in its glow over the floor and the step,
//! the footprints' and the scorches' dark — what the web test checks in the
//! browser (crates/fanalor-player/web/test/decals3d.mjs). Skips without a GPU
//! adapter.
//!
//! Set `FANALOR_SHOT_DIR` to a folder to keep the pictures.

use std::path::PathBuf;

use fanalor_assets::AssetPath;
use fanalor_core::{App, Headless, Screenshot, ScreenshotError};
use fanalor_scene::Name;

const WIDTH: u32 = 960;
const HEIGHT: u32 = 540;

fn shoot(session: &mut Headless, name: &str) -> Option<Screenshot> {
    let shot = match session.screenshot(WIDTH, HEIGHT) {
        Ok(shot) => shot,
        Err(ScreenshotError::NoDevice) => {
            eprintln!("no GPU adapter; skipping");
            return None;
        }
        Err(e) => panic!("{e}"),
    };
    if let Some(dir) = std::env::var_os("FANALOR_SHOT_DIR") {
        shot.save_png(&PathBuf::from(dir).join(name))
            .expect("the picture is written");
    }
    Some(shot)
}

/// How many pixels are `colour` (within 6 a channel, as the web test takes
/// them) and their middle.
fn find(shot: &Screenshot, colour: [u8; 3]) -> (usize, [f32; 2]) {
    let (mut count, mut sum) = (0, [0.0; 2]);
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let p = shot.pixel(x, y).expect("on the picture");
            if (0..3).all(|i| p[i].abs_diff(colour[i]) <= 6) {
                count += 1;
                sum[0] += x as f32;
                sum[1] += y as f32;
            }
        }
    }
    (count, sum.map(|s| s / count.max(1) as f32))
}

fn near(at: [f32; 2], wanted: [f32; 2]) -> bool {
    (0..2).all(|i| (at[i] - wanted[i]).abs() < 4.0)
}

#[test]
fn the_sample_draws_its_ring_its_footprints_and_its_scorches() {
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let app = App::default().with_asset_root(assets);
    let scene = AssetPath::new("scenes/decals3d.ron").expect("valid");
    let mut session = Headless::open(app, &scene).expect("the decal sample loads");
    let Some(shot) = shoot(&mut session, "decals3d-scene.png") else {
        return;
    };
    // The ring over the floor and the step, and its inside: the colours and
    // the places the web test looks for.
    let (ring, at) = find(&shot, [217, 151, 89]);
    assert!((4_200..4_700).contains(&ring), "{ring} of the ring");
    assert!(near(at, [578.2, 281.9]), "{at:?}");
    let (inside, at) = find(&shot, [143, 108, 96]);
    assert!((43_000..45_500).contains(&inside), "{inside} of the area");
    assert!(near(at, [574.7, 261.2]), "{at:?}");
    let (scorch, at) = find(&shot, [28, 27, 30]);
    assert!((2_000..2_700).contains(&scorch), "{scorch} of the scorch");
    assert!(near(at, [288.4, 227.2]), "{at:?}");
    assert_eq!(find(&shot, [255, 0, 255]).0, 0, "nothing missing");

    // Without the footprints the floor under them is the floor: each darkened
    // its own place, the last one under the area's tint.
    let world = session.world_mut();
    let prints: Vec<_> = world
        .query::<Name>()
        .filter(|(_, name)| name.as_str().starts_with("Footprint"))
        .map(|(entity, _)| entity)
        .collect();
    assert_eq!(prints.len(), 9);
    for &print in &prints {
        world.despawn(print);
    }
    let clean = shoot(&mut session, "decals3d-scene-clean.png").expect("as the first");
    let dark = |x: u32, y: u32| {
        let (a, b) = (shot.pixel(x, y), clean.pixel(x, y));
        let (a, b) = (a.expect("on the picture"), b.expect("on the picture"));
        (0..3).any(|i| a[i] + 8 < b[i])
    };
    let places = [
        [30, 435],
        [92, 451],
        [171, 420],
        [237, 431],
        [306, 397],
        [378, 401],
        [435, 365],
        [506, 361],
        [550, 325],
    ];
    for [x, y] in places {
        let trod = (x - 25..x + 25)
            .flat_map(|x| (y - 12..y + 12).map(move |y| (x, y)))
            .filter(|&(x, y)| dark(x, y))
            .count();
        assert!(trod > 150, "{trod} at ({x}, {y})");
    }
}
