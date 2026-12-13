//! A headless run whose device is lost (stage 165, decision d158): the
//! screenshot that notices the loss is `Err(DeviceLost)` and draws
//! nothing, the device and every store are made again meanwhile, and the
//! next screenshot is the healthy frame again, pixel for pixel; the game
//! keeps stepping, and each loss is logged exactly once. A second and a
//! third loss recover too; a device lost on every try is left lost.
//!
//! 2D scenes (sprites, tiles, text, lights with normal maps and cookies)
//! and 3D ones (a glTF model's images, a panorama sky) and both in one
//! frame, so the first, healthy screenshot has made every store a frame
//! uses. On the strict headless device a store left on the old device is
//! a validation error, which panics. One test, its scenes one after
//! another: the log capture sees every thread's lines, and each scene
//! counts its own. Skips without a GPU adapter, unless
//! `FANALOR_REQUIRE_GPU=1`.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use fanalor_assets::AssetPath;
use fanalor_core::logging::LogLine;
use fanalor_core::{logging, App, Headless, Screenshot, ScreenshotError};
use fanalor_render::wgpu;

const SIZE: u32 = 64;
/// Set to `1`, a machine with no GPU adapter fails the test instead of
/// skipping it.
const REQUIRE_GPU: &str = "FANALOR_REQUIRE_GPU";

fn assets() -> PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets")
}

/// `scene`, opened, and its healthy first frame; `None` without an adapter.
fn open(scene: &str) -> Option<(Headless, Screenshot)> {
    let app = App::default().with_asset_root(assets());
    let mut session = Headless::open(app, &AssetPath::new(scene).expect("valid"))
        .unwrap_or_else(|e| panic!("{scene} loads: {e}"));
    match session.screenshot(SIZE, SIZE) {
        Ok(shot) => Some((session, shot)),
        Err(ScreenshotError::NoDevice) if std::env::var_os(REQUIRE_GPU).is_none() => None,
        Err(e) => panic!("{scene}'s healthy frame: {e}"),
    }
}

/// Destroys the run's device and polls, as a driver reset would leave it.
fn lose(session: &Headless) {
    let gpu = session.gpu().expect("a screenshot made the device");
    gpu.device().destroy();
    let _ = gpu.poll(wgpu::PollType::Poll);
    assert!(gpu.is_lost(), "lost after one poll");
}

/// Screenshots until one draws, within `limit`: how many were nothing,
/// and the first drawn one.
fn until_drawn(session: &mut Headless, limit: Duration) -> (usize, Screenshot) {
    let start = Instant::now();
    let mut undrawn = 0;
    loop {
        match session.screenshot(SIZE, SIZE) {
            Ok(shot) => return (undrawn, shot),
            Err(ScreenshotError::DeviceLost) => undrawn += 1,
            Err(e) => panic!("after the loss: {e}"),
        }
        assert!(
            start.elapsed() < limit,
            "nothing drawn {} s after the loss ({undrawn} screenshots)",
            limit.as_secs()
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// How many pixels differ between two shots of one size.
fn differing(a: &Screenshot, b: &Screenshot) -> usize {
    assert_eq!((a.width, a.height), (b.width, b.height));
    a.rgba
        .chunks(4)
        .zip(b.rgba.chunks(4))
        .filter(|(x, y)| x != y)
        .count()
}

/// Lines of `logs` containing `text`.
fn said<'a>(logs: &'a [LogLine], text: &str) -> Vec<&'a LogLine> {
    logs.iter()
        .filter(|line| line.message.contains(text))
        .collect()
}

/// Loses `scene`'s device once: the next screenshot is nothing, the one
/// after the healthy frame again, the loss and the recovery said once
/// each. `false` without an adapter.
fn recovers_the_same_frame(scene: &str) -> bool {
    let Some((mut session, healthy)) = open(scene) else {
        return false;
    };
    session.take_logs();
    lose(&session);

    assert_eq!(
        session.screenshot(SIZE, SIZE),
        Err(ScreenshotError::DeviceLost),
        "{scene}: the screenshot noticing the loss draws nothing"
    );
    let (undrawn, again) = until_drawn(&mut session, Duration::from_secs(1));
    assert_eq!(undrawn, 0, "{scene}: the very next screenshot draws");
    assert_eq!(
        differing(&healthy, &again),
        0,
        "{scene}: the {SIZE}x{SIZE} frame again, pixel for pixel"
    );
    assert!(
        !session.gpu().expect("a device").is_lost(),
        "{scene}: on a live device"
    );

    let logs = session.take_logs();
    let lost = said(&logs, "the GPU device was lost");
    assert_eq!(lost.len(), 1, "{scene}: the loss logged once: {logs:#?}");
    assert_eq!(lost[0].level, log::Level::Error);
    assert!(lost[0].message.contains("Destroyed"), "{}", lost[0].message);
    let made = said(&logs, "the GPU device was made again");
    assert_eq!(made.len(), 1, "{scene}: the recovery logged once");
    assert_eq!(made[0].level, log::Level::Info);
    true
}

/// mixed3d.ron's device lost four times: made again at once, after 1 s,
/// after 2 s (each loss soon after a recovery waits longer), the game
/// stepping on; the fourth loss in a row, the third quick one, is left
/// lost.
fn recovers_three_times_then_gives_up() {
    let Some((mut session, healthy)) = open("scenes/mixed3d.ron") else {
        return;
    };
    session.take_logs();

    lose(&session);
    assert_eq!(
        session.screenshot(SIZE, SIZE),
        Err(ScreenshotError::DeviceLost),
        "the screenshot noticing the loss"
    );
    let frames = session.frames();
    session.step(60, 0.0);
    assert_eq!(session.frames(), frames + 60, "the game steps 60 frames on");
    let (_, first) = until_drawn(&mut session, Duration::from_secs(1));
    assert_eq!(differing(&healthy, &first), 0, "the frame again");

    // Soon after the recovery: a quick loss, its first try after 1 s.
    lose(&session);
    let start = Instant::now();
    let (undrawn, second) = until_drawn(&mut session, Duration::from_secs(5));
    let waited = start.elapsed();
    assert!(undrawn >= 1, "the screenshot noticing it is nothing");
    assert!(
        waited >= Duration::from_secs(1),
        "the second try waits 1 s, not {waited:?}"
    );
    assert_eq!(differing(&healthy, &second), 0, "the frame again");

    // The second quick loss waits 2 s; a third is one too many.
    lose(&session);
    let (_, third) = until_drawn(&mut session, Duration::from_secs(6));
    assert_eq!(differing(&healthy, &third), 0, "the frame again");
    lose(&session);
    for _ in 0..3 {
        assert_eq!(
            session.screenshot(SIZE, SIZE),
            Err(ScreenshotError::DeviceLost),
            "left lost after 3 quick losses"
        );
    }
    let frames = session.frames();
    session.step(10, 0.0);
    assert_eq!(session.frames(), frames + 10, "the game still steps");

    let logs = session.take_logs();
    assert_eq!(
        said(&logs, "the GPU device was lost").len(),
        4,
        "4 losses, each said once: {logs:#?}"
    );
    assert_eq!(said(&logs, "the GPU device was made again").len(), 3);
    assert_eq!(
        said(&logs, "gave up making the GPU device again").len(),
        1,
        "giving up said once"
    );
}

#[test]
fn a_lost_device_is_made_again_and_draws_the_same_2d_and_3d_frames() {
    logging::init_captured();
    for scene in [
        "scenes/platformer.ron",
        "scenes/lights.ron",
        "scenes/models3d.ron",
        "scenes/sky3d.ron",
    ] {
        if !recovers_the_same_frame(scene) {
            eprintln!("no GPU adapter; skipping");
            return;
        }
    }
    recovers_three_times_then_gives_up();
}
