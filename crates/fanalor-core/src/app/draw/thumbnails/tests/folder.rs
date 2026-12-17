//! A folder of 20 prefabs: drawn one a frame, all within 25 frames, kept;
//! reopened, all 20 read from disk in the first frame and none drawn; a
//! kept picture corrupted since, drawn again and said once.

use fanalor_assets::AssetPath;

use super::helpers::{assets, frame, session, sprite_prefab};
use crate::app::draw::thumbnails::cache_dir;
use crate::app::ui_views::RecordedViews;

/// How many prefabs the folder holds.
const COUNT: usize = 20;

#[test]
fn a_folder_of_prefabs_is_drawn_one_a_frame_then_read_back_all_at_once() {
    crate::logging::init_captured();
    let project = fanalor_testkit::scratch_root();
    let assets = assets(&project);
    let paths: Vec<AssetPath> = (0..COUNT)
        .map(|n| {
            let shade = n as f32 / COUNT as f32;
            sprite_prefab(
                &assets,
                &format!("prefabs/p{n:02}.prefab.ron"),
                [shade, 1.0 - shade, 0.5, 1.0],
            )
        })
        .collect();

    // The first session: nothing kept, so every one is drawn.
    let Some(mut first) = session(&assets) else {
        return;
    };
    let mut views = RecordedViews::default();
    let mut frames = 0;
    while first.app().asset_thumbnails.stats().shown < COUNT && frames < 60 {
        frame(&mut first, &mut views, &paths);
        frames += 1;
    }
    let stats = first.app().asset_thumbnails.stats();
    assert_eq!(stats.drawn, COUNT as u64, "{stats:?}");
    assert_eq!(stats.read, 0);
    assert_eq!(stats.most_drawn_in_a_frame, 1, "at most one a frame");
    let first_asked = stats.first_asked.expect("asked");
    let within = stats.last_shown.expect("shown") - first_asked + 1;
    assert!(within <= 25, "all {COUNT} within {within} frames");
    let ids = frame(&mut first, &mut views, &paths);
    assert!(
        ids.iter().all(Option::is_some),
        "every tile has its picture"
    );
    let kept = std::fs::read_dir(cache_dir(&assets))
        .expect("the cache folder")
        .count();
    assert_eq!(kept, COUNT, "one file a picture");
    drop(first);

    // Reopened: every picture from disk, in the first frame, none drawn.
    let Some(mut second) = session(&assets) else {
        return;
    };
    let mut views = RecordedViews::default();
    frame(&mut second, &mut views, &paths);
    let stats = second.app().asset_thumbnails.stats();
    assert_eq!(stats.drawn, 0, "{stats:?}");
    assert_eq!(stats.read, COUNT as u64);
    assert_eq!(stats.shown, COUNT);
    assert_eq!(
        stats.last_shown, stats.first_asked,
        "all in the first frame"
    );
    let ids = frame(&mut second, &mut views, &paths);
    assert!(ids.iter().all(Option::is_some));
    drop(second);

    // One kept picture corrupted: drawn again, said once; the rest read.
    let mut logs = crate::logging::capture();
    let corrupt = std::fs::read_dir(cache_dir(&assets))
        .expect("the cache folder")
        .flatten()
        .next()
        .expect("a kept file")
        .path();
    std::fs::write(&corrupt, b"\x89PNG but not one").expect("written");
    let Some(mut third) = session(&assets) else {
        return;
    };
    let mut views = RecordedViews::default();
    for _ in 0..3 {
        frame(&mut third, &mut views, &paths);
    }
    let stats = third.app().asset_thumbnails.stats();
    assert_eq!(
        (stats.read, stats.drawn),
        (COUNT as u64 - 1, 1),
        "{stats:?}"
    );
    assert_eq!(stats.shown, COUNT);
    let said = logs
        .drain()
        .into_iter()
        .filter(|l| l.message.contains(&corrupt.display().to_string()))
        .count();
    assert_eq!(said, 1, "the corrupt file said once");
}
