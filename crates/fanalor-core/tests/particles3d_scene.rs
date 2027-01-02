//! The shipped particle sample, `scenes/particles3d.ron`, through the
//! engine's own frame, headless: a still puff before the wall in its own
//! colour, the one behind it hidden, two of an additive emitter adding up,
//! the fire brighter than the wall — what the web test checks in the
//! browser (crates/fanalor-player/web/test/particles3d.mjs). Skips without
//! a GPU adapter.
//!
//! Set `FANALOR_SHOT_DIR` to a folder to keep the picture.

use std::path::PathBuf;

use fanalor_assets::AssetPath;
use fanalor_core::{App, Headless, Screenshot, ScreenshotError};
use fanalor_scene::{Name, ParticleEmitter3D};

const WIDTH: u32 = 960;
const HEIGHT: u32 = 540;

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
fn find(shot: &Screenshot, colour: [u8; 3]) -> (usize, [f32; 2]) {
    let (mut count, mut sum) = (0, [0.0; 2]);
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let p = shot.pixel(x, y).expect("on the picture");
            if (0..3).all(|i| p[i].abs_diff(colour[i]) <= 4) {
                count += 1;
                sum[0] += x as f32;
                sum[1] += y as f32;
            }
        }
    }
    (count, sum.map(|s| s / count.max(1) as f32))
}

#[test]
fn the_sample_draws_its_puffs_hidden_shown_and_added() {
    let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let app = App::default().with_asset_root(assets);
    let mut session = Headless::open(
        app,
        &AssetPath::new("scenes/particles3d.ron").expect("valid"),
    )
    .expect("the particle sample loads");
    session.step(240, 1.0 / 60.0);
    let shot = match session.screenshot(WIDTH, HEIGHT) {
        Ok(shot) => shot,
        Err(ScreenshotError::NoDevice) => {
            eprintln!("no GPU adapter; skipping");
            return;
        }
        Err(e) => panic!("{e}"),
    };
    if let Some(dir) = std::env::var_os("FANALOR_SHOT_DIR") {
        shot.save_png(&PathBuf::from(dir).join("particles3d-scene.png"))
            .expect("the picture is written");
    }
    // A ring 1.5 m across 6 m away: 117 px square, its band under half.
    let (before, at) = find(&shot, encode([0.1, 0.8, 0.1]));
    assert!((3_000..8_000).contains(&before), "{before} green pixels");
    assert!(
        (at[0] - 246.0).abs() < 4.0 && (at[1] - 231.0).abs() < 4.0,
        "{at:?}"
    );
    let (behind, _) = find(&shot, encode([0.2, 0.9, 1.0]));
    assert_eq!(behind, 0, "the wall hides it");
    let (added, at) = find(&shot, encode([0.6, 0.0, 0.8]));
    assert!((3_000..8_000).contains(&added), "{added} violet pixels");
    assert!(
        (at[0] - 760.6).abs() < 4.0 && (at[1] - 231.0).abs() < 4.0,
        "{at:?}"
    );
    assert_eq!(find(&shot, [255, 0, 255]).0, 0, "nothing missing");
    // The fire, over the wall behind it.
    let world = session.world();
    let (fire, _) = world
        .query::<Name>()
        .find(|(_, n)| n.as_str() == "Fire")
        .expect("a fire");
    let alive = world
        .get::<ParticleEmitter3D>(fire)
        .map_or(0, ParticleEmitter3D::alive);
    assert!((45..85).contains(&alive), "{alive} alive");
    let brightest = (400..480)
        .flat_map(|x| (280..400).map(move |y| (x, y)))
        .map(|(x, y)| shot.pixel(x, y).expect("on the picture"))
        .map(|p| u32::from(p[0]) + u32::from(p[1]))
        .max();
    assert!(brightest > Some(400), "{brightest:?}");
}
