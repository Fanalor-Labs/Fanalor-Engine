//! A whole frame of the 3D sample, `games/courtyard` (stage 160): its game
//! ticked and its fixed physics stepped, then drawn headless — the sun's
//! shadows, the HDR sky, the minimap's `Camera3D` and the TV's `Camera2D`
//! into their render textures, the billboard, the HUD.
//!
//! Two numbers of the same frame: the wall clock of tick and draw, and the
//! GPU's own time for the frame's passes, read with the renderer's GPU
//! timer (timestamp queries), so a regression in the shaders shows apart
//! from one on the CPU. Each at the three qualities a player may pick.

use std::path::PathBuf;
use std::time::Instant;

use courtyard::{Courtyard, FIRST_SCENE};
use fanalor_assets::AssetPath;
use fanalor_core::{App, GraphicsQuality, Headless, ScreenshotError, WindowConfig};
use fanalor_render::glam::Vec2;

use super::{Bench, Outcome};
use crate::harness::{iter, measure, Config};
use crate::stats::Stats;

/// The shot's size, as the 2D and mixed frames take theirs.
const WIDTH: u32 = 640;
const HEIGHT: u32 = 360;
/// A tick at the player's rate.
const FRAME: f32 = 1.0 / 60.0;

pub(super) fn benches() -> Vec<Bench> {
    vec![
        // The project's own settings: a computer's until its player picks.
        headless("courtyard_frame/headless/640x360", GraphicsQuality::High),
        headless(
            "courtyard_frame/headless/medium/640x360",
            GraphicsQuality::Medium,
        ),
        headless("courtyard_frame/headless/low/640x360", GraphicsQuality::Low),
        gpu("courtyard_frame/gpu/640x360", GraphicsQuality::High),
        gpu(
            "courtyard_frame/gpu/medium/640x360",
            GraphicsQuality::Medium,
        ),
        gpu("courtyard_frame/gpu/low/640x360", GraphicsQuality::Low),
    ]
}

/// The frame on the wall clock at `quality`: its tick, its steps, its draw
/// and the picture read back.
fn headless(name: &'static str, quality: GraphicsQuality) -> Bench {
    // A software rasterizer on every core, as `frame/` is: as noisy.
    Bench::new(name, 65.0, move |config| {
        let mut session = match open(quality) {
            Ok(session) => session,
            Err(skip) => return skip,
        };
        // A frame that would not draw mid-run fails the run, rather
        // than timing the error.
        let mut broke = None;
        let stats = measure(
            config,
            1,
            iter(|| {
                session.step(1, FRAME);
                match session.screenshot(WIDTH, HEIGHT) {
                    Ok(shot) => Some(shot.width),
                    Err(e) => {
                        broke.get_or_insert(e);
                        None
                    }
                }
            }),
        );
        match broke {
            Some(e) => drawing_failed(e),
            None => stats.into(),
        }
    })
}

/// The GPU's own time for the same frame's passes.
fn gpu(name: &'static str, quality: GraphicsQuality) -> Bench {
    Bench::new(name, 65.0, move |config| {
        let mut session = match open(quality) {
            Ok(session) => session,
            Err(skip) => return skip,
        };
        if session.gpu_timing_supported() != Some(true) {
            return Outcome::Skipped("the adapter has no timestamp queries".to_owned());
        }
        session.set_gpu_timing(true);
        gpu_frames(&mut session, config)
    })
}

/// The courtyard loaded with its game, one frame drawn at `quality`: the
/// device made and the textures uploaded, a one-off kept off the clock.
///
/// Only a machine with no GPU adapter skips. A scene that will not load
/// or a frame that will not draw is the sample broken, and fails: a skip
/// would pass CI's comparison silently.
fn open(quality: GraphicsQuality) -> Result<Headless, Outcome> {
    let root = PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../games/courtyard/assets"
    ));
    let app = App::new(WindowConfig::default())
        .with_asset_root(root)
        .with_game(Courtyard::default());
    let scene = AssetPath::new(FIRST_SCENE).expect("a valid asset path");
    let mut session = Headless::open(app, &scene)
        .map_err(|e| Outcome::Failed(format!("{scene:?} would not load: {e}")))?
        .with_screen(Vec2::new(WIDTH as f32, HEIGHT as f32));
    session.graphics_mut().set_quality(quality);
    session.step(1, FRAME);
    match session.screenshot(WIDTH, HEIGHT) {
        Ok(_) => Ok(session),
        Err(e) => Err(drawing_failed(e)),
    }
}

/// What a frame that would not draw comes to: a skip with no adapter, a
/// failure otherwise.
fn drawing_failed(error: ScreenshotError) -> Outcome {
    match error {
        ScreenshotError::NoDevice => Outcome::Skipped("no GPU adapter".to_owned()),
        other => Outcome::Failed(format!("a frame would not draw: {other}")),
    }
}

/// The GPU time of `config.samples` frames after its warm-up, in
/// nanoseconds each: every pass the frame's encoders timed, added up.
/// Reading the shot back waits for the GPU, so a frame's timings have
/// landed when the next one starts. A frame that timed nothing is a
/// failure, not a zero.
fn gpu_frames(session: &mut Headless, config: &Config) -> Outcome {
    let started = Instant::now();
    while started.elapsed() < config.warm_up {
        session.step(1, FRAME);
        if let Err(e) = session.screenshot(WIDTH, HEIGHT) {
            return drawing_failed(e);
        }
    }
    // Drop what the warm-up timed.
    let _ = session.gpu_timings();
    let samples = config.samples.max(1);
    let mut times = Vec::with_capacity(samples);
    for _ in 0..samples {
        session.step(1, FRAME);
        if let Err(e) = session.screenshot(WIDTH, HEIGHT) {
            return drawing_failed(e);
        }
        let passes = session.gpu_timings();
        if passes.is_empty() {
            return Outcome::Failed("a frame came back with no GPU timings".to_owned());
        }
        let ms: f64 = passes.iter().map(|(_, ms)| ms).sum();
        times.push(ms * 1_000_000.0);
    }
    Stats::of(&times, 1).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_missing_adapter_skips() {
        assert!(matches!(
            drawing_failed(ScreenshotError::NoDevice),
            Outcome::Skipped(_)
        ));
        assert!(matches!(
            drawing_failed(ScreenshotError::Write("disk full".to_owned())),
            Outcome::Failed(_)
        ));
        // A frame the GPU never handed back is a failure, not a skip and
        // not a black frame timed as if drawn.
        assert!(matches!(
            drawing_failed(ScreenshotError::Readback(
                fanalor_render::ReadbackError::NotMapped
            )),
            Outcome::Failed(_)
        ));
    }
}
