//! The asset browser's thumbnails (stage 183): a frame of a thousand
//! tiles on screen, each with its picture already made — what every
//! frame of a browsed folder costs once nothing is left to draw: each
//! tile's ask, and the update's scheduling past every one of them.

use fanalor_assets::AssetPath;
use fanalor_core::{App, Headless, ScreenshotError};
use fanalor_testkit::synth::{sine, wav_mono16};
use fanalor_testkit::Scratch;

use super::{Bench, Outcome};
use crate::harness::{iter, measure};

/// Tiles on screen: a long folder at a small tile size.
const TILES: usize = 1_000;
/// Samples in each sound: a hundredth of a second at 48 kHz.
const SAMPLES: u32 = 480;

pub(super) fn benches() -> Vec<Bench> {
    vec![Bench::new(
        format!("thumbnails/{TILES}-shown"),
        20.0,
        |config| {
            let root = Scratch::new("fanalor-bench-thumbnails");
            let assets = root.join("assets");
            let paths = match sounds(&assets) {
                Ok(paths) => paths,
                Err(e) => return Outcome::Skipped(format!("the sounds would not write: {e}")),
            };
            let mut session = Headless::new(App::default().with_asset_root(&assets));
            match session.screenshot(1, 1) {
                Ok(_) => {}
                Err(ScreenshotError::NoDevice) => {
                    return Outcome::Skipped("no GPU adapter".to_owned())
                }
                Err(e) => return Outcome::Failed(format!("the device: {e}")),
            }
            // Drawn one a frame and kept: not timed.
            let mut frames = 0;
            while session.thumbnails(&paths).shown < TILES {
                frames += 1;
                if frames > TILES * 2 {
                    let stats = session.thumbnails(&paths);
                    return Outcome::Failed(format!("not every picture made: {stats:?}"));
                }
            }
            let stats = measure(config, 1, iter(|| session.thumbnails(&paths).shown));
            let after = session.thumbnails(&paths);
            if after.drawn != TILES as u64 || after.shown != TILES {
                return Outcome::Failed(format!("a picture made again while timed: {after:?}"));
            }
            stats.into()
        },
    )]
}

/// A thousand short sounds, each a tone of its own, under `assets`.
fn sounds(assets: &std::path::Path) -> std::io::Result<Vec<AssetPath>> {
    std::fs::create_dir_all(assets.join("sounds"))?;
    (0..TILES)
        .map(|n| {
            let pitch = 200.0 + n as f64;
            let samples: Vec<f64> = (0..SAMPLES)
                .map(|i| 0.5 * sine(pitch * f64::from(i) / 48_000.0))
                .collect();
            let name = format!("sounds/s{n:04}.wav");
            std::fs::write(assets.join(&name), wav_mono16(&samples, 48_000))?;
            AssetPath::new(&name).map_err(|e| std::io::Error::other(e.to_string()))
        })
        .collect()
}
