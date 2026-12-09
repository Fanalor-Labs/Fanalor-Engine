//! A headless run whose device is lost (stage 165): the next screenshot is
//! `Err(DeviceLost)` and draws nothing, the game keeps stepping, and the
//! loss is logged exactly once however many screenshots follow.
//!
//! `scenes/mixed3d.ron` — both worlds in one frame — so the first,
//! healthy screenshot has made every store a frame uses. Skips without a
//! GPU adapter.

use std::path::PathBuf;

use fanalor_assets::AssetPath;
use fanalor_core::{logging, App, Headless, ScreenshotError};
use fanalor_render::wgpu;

const SIZE: u32 = 64;

fn assets() -> PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}

#[test]
fn a_lost_device_stops_the_screenshots_says_so_once_and_the_game_goes_on() {
    logging::init_captured();
    let app = App::default().with_asset_root(assets());
    let mut session = Headless::open(app, &AssetPath::new("scenes/mixed3d.ron").expect("valid"))
        .expect("the mixed sample loads");
    match session.screenshot(SIZE, SIZE) {
        Ok(_) => {}
        Err(ScreenshotError::NoDevice) => {
            eprintln!("no GPU adapter; skipping");
            return;
        }
        Err(e) => panic!("the healthy frame: {e}"),
    }
    session.take_logs();

    let gpu = session.gpu().expect("the screenshot made the device");
    gpu.device().destroy();
    let _ = gpu.device().poll(wgpu::PollType::Poll);
    assert!(gpu.is_lost(), "lost after one poll");

    assert_eq!(
        session.screenshot(SIZE, SIZE),
        Err(ScreenshotError::DeviceLost),
        "the next screenshot"
    );
    let frames = session.frames();
    session.step(60, 1.0 / 60.0);
    assert_eq!(session.frames(), frames + 60, "the game steps 60 frames on");
    assert_eq!(
        session.screenshot(SIZE, SIZE),
        Err(ScreenshotError::DeviceLost),
        "and every later one"
    );

    let logs = session.take_logs();
    let said: Vec<_> = logs
        .iter()
        .filter(|line| line.message.contains("the GPU device was lost"))
        .collect();
    assert_eq!(said.len(), 1, "the loss logged exactly once: {logs:#?}");
    assert_eq!(said[0].level, log::Level::Error);
    assert!(
        said[0].message.contains("Destroyed"),
        "with its reason: {}",
        said[0].message
    );
}
