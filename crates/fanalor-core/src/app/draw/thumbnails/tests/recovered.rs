//! A rebuild of the GPU stores (a device made again): every picture let
//! go of and its UI id freed, then read back from the disk cache, none
//! drawn again.

use super::helpers::{assets, frame, session, sprite_prefab};
use crate::app::ui_views::RecordedViews;

#[test]
fn after_a_rebuild_the_pictures_come_back_from_the_disk_cache() {
    let project = fanalor_testkit::scratch_root();
    let assets = assets(&project);
    let asked = [sprite_prefab(
        &assets,
        "one.prefab.ron",
        [1.0, 0.5, 0.0, 1.0],
    )];
    let Some(mut session) = session(&assets) else {
        return;
    };
    let mut views = RecordedViews::default();
    frame(&mut session, &mut views, &asked);
    let id = frame(&mut session, &mut views, &asked)[0].expect("drawn and shown");
    assert!(views.views.contains_key(&id));

    session.app_mut().rebuild_gpu_stores_for(Some(&mut views));
    assert!(!views.views.contains_key(&id), "its UI id freed");
    assert_eq!(session.app().asset_thumbnails.stats().shown, 0);

    frame(&mut session, &mut views, &asked);
    let again = frame(&mut session, &mut views, &asked)[0].expect("shown again");
    assert!(views.views.contains_key(&again));
    let stats = session.app().asset_thumbnails.stats();
    assert_eq!(
        (stats.drawn, stats.read, stats.shown),
        (1, 1, 1),
        "{stats:?}"
    );
}
