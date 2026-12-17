//! What is not drawn: a draw that keeps coming back empty given up on
//! after [`TRIES`], one that fails given up on at once — each said once,
//! not tried again after a lost device, tried again when its file
//! changes — and one not drawable yet holding up nothing behind it.

use fanalor_assets::AssetPath;

use super::fake::{opaque, sounds, tick, Fake};
use super::helpers::assets;
use crate::app::draw::thumbnails::update::Unpainted;
use crate::app::draw::thumbnails::{AssetThumbnails, TRIES};

/// How many of the captured lines name `path`.
fn said_of(logs: &mut crate::logging::LogCapture, path: &AssetPath) -> usize {
    logs.drain()
        .into_iter()
        .filter(|l| l.message.contains(path.as_str()))
        .count()
}

#[test]
fn a_draw_coming_back_empty_is_given_up_on_after_its_tries_said_once() {
    crate::logging::init_captured();
    let mut logs = crate::logging::capture();
    let project = fanalor_testkit::scratch_root();
    let assets = assets(&project);
    let paths = sounds(&assets, "sounds", "retried", 1, 16);
    let mut painter = Fake::new(
        &assets,
        Box::new(|_| Err(Unpainted::Retry("nothing came back".to_owned()))),
    );
    let mut thumbnails = AssetThumbnails::default();

    for _ in 0..TRIES + 10 {
        tick(&mut thumbnails, &mut painter, &paths);
    }
    assert_eq!(painter.draws_of(&paths[0]), TRIES as usize);
    assert_eq!(said_of(&mut logs, &paths[0]), 1, "given up on, said once");

    // A lost device does not try it again; a change to its file does.
    thumbnails.forget_gpu(&mut |_| {});
    for _ in 0..5 {
        tick(&mut thumbnails, &mut painter, &paths);
    }
    assert_eq!(painter.draws_of(&paths[0]), TRIES as usize);
    thumbnails.file_changed(&paths[0]);
    tick(&mut thumbnails, &mut painter, &paths);
    assert_eq!(painter.draws_of(&paths[0]), TRIES as usize + 1);
}

#[test]
fn a_failed_draw_is_said_once_and_not_tried_again_until_its_file_changes() {
    crate::logging::init_captured();
    let mut logs = crate::logging::capture();
    let project = fanalor_testkit::scratch_root();
    let assets = assets(&project);
    let paths = sounds(&assets, "sounds", "failing", 1, 16);
    let mut painter = Fake::new(
        &assets,
        Box::new(|_| Err(Unpainted::Failed("not a sound".to_owned()))),
    );
    let mut thumbnails = AssetThumbnails::default();

    for _ in 0..10 {
        tick(&mut thumbnails, &mut painter, &paths);
    }
    thumbnails.forget_gpu(&mut |_| {});
    for _ in 0..10 {
        tick(&mut thumbnails, &mut painter, &paths);
    }
    assert_eq!(painter.draws_of(&paths[0]), 1, "tried once");
    assert_eq!(said_of(&mut logs, &paths[0]), 1, "said once");
    assert_eq!(thumbnails.stats().shown, 0, "its badge shown");

    thumbnails.file_changed(&paths[0]);
    tick(&mut thumbnails, &mut painter, &paths);
    assert_eq!(painter.draws_of(&paths[0]), 2, "tried again once changed");
}

#[test]
fn one_not_drawable_yet_holds_up_none_behind_it_and_is_never_given_up() {
    crate::logging::init_captured();
    let mut logs = crate::logging::capture();
    let project = fanalor_testkit::scratch_root();
    let assets = assets(&project);
    let waiting = AssetPath::new("prefabs/waiting.prefab.ron").expect("valid");
    let behind = sounds(&assets, "sounds", "behind", 3, 16);
    let paths: Vec<AssetPath> = std::iter::once(waiting.clone()).chain(behind).collect();
    let first = waiting.clone();
    let mut painter = Fake::new(
        &assets,
        Box::new(move |path| {
            if *path == first {
                Err(Unpainted::NotYet)
            } else {
                Ok(opaque())
            }
        }),
    );
    let mut thumbnails = AssetThumbnails::default();

    for frame in 1..=3 {
        tick(&mut thumbnails, &mut painter, &paths);
        assert_eq!(thumbnails.stats().shown, frame, "one behind it a frame");
    }
    for _ in 0..TRIES + 5 {
        tick(&mut thumbnails, &mut painter, &paths);
    }
    assert_eq!(
        painter.draws_of(&waiting),
        TRIES as usize + 8,
        "asked every frame"
    );
    assert_eq!(said_of(&mut logs, &waiting), 0, "never given up on");
}
