//! A loss during recovery (decision d158): the device made to replace a
//! lost one is itself lost before anything is built on it. The try fails
//! without a panic — on the strict headless device too — the lost renderer
//! stays in place, and the next try draws the healthy frame again. And a
//! hook installed for every loss runs on each.

use std::cell::RefCell;
use std::rc::Rc;

use fanalor_assets::AssetPath;
use fanalor_render::{wgpu, Renderer};

use super::{Headless, ScreenshotError};
use crate::app::App;

const SIZE: u32 = 48;
/// Set to `1`, a machine with no GPU adapter fails the test instead of
/// skipping it.
const REQUIRE_GPU: &str = "FANALOR_REQUIRE_GPU";

#[test]
fn a_device_lost_before_it_is_installed_is_a_failed_try_and_the_next_draws() {
    crate::logging::init_captured();
    let mut logs = crate::logging::capture();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let app = App::default().with_asset_root(root);
    let scene = AssetPath::new("scenes/mixed3d.ron").expect("valid");
    let mut session = Headless::open(app, &scene).expect("the mixed sample loads");
    let healthy = match session.screenshot(SIZE, SIZE) {
        Ok(shot) => shot,
        Err(ScreenshotError::NoDevice) if std::env::var_os(REQUIRE_GPU).is_none() => {
            eprintln!("no GPU adapter; skipping");
            return;
        }
        Err(e) => panic!("the healthy frame: {e}"),
    };
    let gpu = session.gpu().expect("the screenshot made the device");
    gpu.device().destroy();
    let _ = gpu.poll(wgpu::PollType::Poll);
    assert!(
        session.app.notice_loss(),
        "the loss noticed, its try planned"
    );

    // The try's device, lost before it is installed — destroyed, not yet
    // polled, as a driver reset mid-recovery would leave it.
    let replacement = Renderer::headless(SIZE, SIZE).expect("an adapter made the first device");
    replacement.context().device().destroy();
    session.app.recovery_arrived(Ok(replacement));
    assert!(
        session.gpu().expect("the lost renderer stays").is_lost(),
        "the lost replacement was not installed"
    );

    // The failed try is followed by another, due at once (it was the first).
    assert_eq!(
        session.screenshot(SIZE, SIZE),
        Err(ScreenshotError::DeviceLost),
        "the screenshot whose frame makes the device again"
    );
    let again = session
        .screenshot(SIZE, SIZE)
        .expect("drawn after the next try");
    let differing = healthy
        .rgba
        .chunks(4)
        .zip(again.rgba.chunks(4))
        .filter(|(a, b)| a != b)
        .count();
    assert_eq!(
        differing, 0,
        "the {SIZE}x{SIZE} frame again, pixel for pixel"
    );
    let refused = logs
        .drain()
        .into_iter()
        .filter(|line| {
            line.message
                .contains("the new device was lost before anything was built on it")
        })
        .count();
    assert_eq!(refused, 1, "the failed try said once");
}

/// Screenshots until one draws, within 5 s.
fn until_drawn(session: &mut Headless) -> crate::Screenshot {
    let start = std::time::Instant::now();
    loop {
        match session.screenshot(SIZE, SIZE) {
            Ok(shot) => return shot,
            Err(ScreenshotError::DeviceLost) => {}
            Err(e) => panic!("after the loss: {e}"),
        }
        assert!(
            start.elapsed().as_secs() < 5,
            "nothing drawn 5 s after the loss"
        );
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// Destroys the session's device and polls, as a driver reset would.
fn lose(session: &Headless) {
    let gpu = session.gpu().expect("a screenshot made the device");
    gpu.device().destroy();
    let _ = gpu.poll(wgpu::PollType::Poll);
}

#[test]
fn an_every_loss_hook_runs_on_each_loss_with_the_world_as_it_stands() {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let record = Rc::clone(&seen);
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let app = App::default()
        .with_asset_root(root)
        .with_every_device_loss(move |world| record.borrow_mut().push(world.entity_count()));
    let scene = AssetPath::new("scenes/platformer.ron").expect("valid");
    let mut session = Headless::open(app, &scene).expect("the platformer loads");
    match session.screenshot(SIZE, SIZE) {
        Ok(_) => {}
        Err(ScreenshotError::NoDevice) if std::env::var_os(REQUIRE_GPU).is_none() => {
            eprintln!("no GPU adapter; skipping");
            return;
        }
        Err(e) => panic!("the healthy frame: {e}"),
    }
    let before = session.world().entity_count();

    lose(&session);
    until_drawn(&mut session);
    // Edited on after the recovery, then lost again.
    session.world_mut().spawn();
    lose(&session);
    until_drawn(&mut session);

    assert_eq!(
        *seen.borrow(),
        [before, before + 1],
        "run on both losses, each with the world as it stood"
    );
}

