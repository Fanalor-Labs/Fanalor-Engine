//! A loss during recovery (decision d158): the device made to replace a
//! lost one is itself lost before anything is built on it. The try fails
//! without a panic — on the strict headless device too — the lost renderer
//! stays in place, and the next try draws the healthy frame again. And a
//! hook installed for every loss runs on each; a model's meshes keep
//! their revisions; the UI's texture ids point at a model's image again,
//! not at the checker it was mid-rebuild.

use std::cell::RefCell;
use std::rc::Rc;

use fanalor_assets::AssetPath;
use fanalor_render::{wgpu, Renderer};
use fanalor_scene::MeshInstance3D;

use super::{Headless, ScreenshotError};
use crate::app::ui_views::RecordedViews;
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

#[test]
fn a_recovery_moves_no_mesh_revision_and_reads_no_model_whole() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let app = App::default().with_asset_root(root);
    let scene = AssetPath::new("scenes/models3d.ron").expect("valid");
    let mut session = Headless::open(app, &scene).expect("the models sample loads");
    let healthy = match session.screenshot(SIZE, SIZE) {
        Ok(shot) => shot,
        Err(ScreenshotError::NoDevice) if std::env::var_os(REQUIRE_GPU).is_none() => {
            eprintln!("no GPU adapter; skipping");
            return;
        }
        Err(e) => panic!("the healthy frame: {e}"),
    };
    let revisions = |session: &Headless| -> Vec<Option<u64>> {
        let meshes = session
            .app
            .world3d
            .meshes
            .as_ref()
            .expect("the meshes drawn");
        session
            .world()
            .query::<MeshInstance3D>()
            .map(|(_, instance)| meshes.revision_of(&instance.mesh))
            .collect()
    };
    let before = revisions(&session);
    assert!(
        before.iter().filter(|revision| revision.is_some()).count() >= 2,
        "the sample's model meshes: {before:?}"
    );

    lose(&session);
    let again = until_drawn(&mut session);
    assert_eq!(revisions(&session), before, "every mesh revision as it was");
    let differing = healthy
        .rgba
        .chunks(4)
        .zip(again.rgba.chunks(4))
        .filter(|(a, b)| a != b)
        .count();
    assert_eq!(
        differing, 0,
        "the {SIZE}x{SIZE} frame again, its images too"
    );
}

#[test]
fn a_rebuild_points_the_ui_at_a_models_image_not_its_checker() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let app = App::default().with_asset_root(&root);
    let scene = AssetPath::new("scenes/models3d.ron").expect("valid");
    let mut session = Headless::open(app, &scene).expect("the models sample loads");
    match session.screenshot(SIZE, SIZE) {
        Ok(_) => {}
        Err(ScreenshotError::NoDevice) if std::env::var_os(REQUIRE_GPU).is_none() => {
            eprintln!("no GPU adapter; skipping");
            return;
        }
        Err(e) => panic!("the healthy frame: {e}"),
    }
    let image = AssetPath::new("models/pair.gltf#Image0").expect("valid");
    let mut views = RecordedViews::default();
    let app = session.app_mut();
    let device = app
        .renderer
        .as_ref()
        .expect("the screenshot made it")
        .context()
        .device()
        .clone();
    let textures = app.textures.as_ref().expect("the sample's textures");
    let handle = textures
        .by_path_handle(&image)
        .expect("the model's image provided");
    app.thumbnails.sync(&mut views, &device, textures);
    let id = app.thumbnails.ids()[&handle];

    app.rebuild_gpu_stores_for(Some(&mut views));

    let textures = app.textures.as_ref().expect("the sample's textures");
    assert!(
        views.views[&id] == *textures.get(handle).raw_view(),
        "the model's image's id shows the image provided again"
    );
    for (&handle, &id) in app.thumbnails.ids() {
        assert!(
            views.views[&id] == *textures.get(handle).raw_view(),
            "every id points at its texture as it now is"
        );
    }
}
