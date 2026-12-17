//! What a frame may spend: nothing without a device, [`READS_PER_FRAME`]
//! pictures read from disk, [`HASH_BYTES_PER_FRAME`] of files read for
//! keys; a thumbnail unasked for [`KEEP_FRAMES`] let go; one whose file
//! changed drawn again rather than read.

use super::fake::{sounds, tick, Fake};
use super::helpers::assets;
use crate::app::draw::thumbnails::{
    cache_dir, AssetThumbnails, State, HASH_BYTES_PER_FRAME, KEEP_FRAMES, READS_PER_FRAME,
};

#[test]
fn without_a_device_nothing_is_drawn_or_kept() {
    let project = fanalor_testkit::scratch_root();
    let assets = assets(&project);
    let paths = sounds(&assets, "sounds", "dark", 3, 16);
    let mut painter = Fake::drawing(&assets);
    painter.device = false;
    let mut thumbnails = AssetThumbnails::default();

    for _ in 0..5 {
        tick(&mut thumbnails, &mut painter, &paths);
    }
    assert!(painter.drawn.is_empty(), "drawn: {:?}", painter.drawn);
    assert!(!cache_dir(&assets).exists(), "nothing written");

    painter.device = true;
    tick(&mut thumbnails, &mut painter, &paths);
    assert_eq!(painter.drawn.len(), 1, "drawn once there is one");
}

#[test]
fn a_folder_seen_before_is_read_back_a_frame_s_worth_at_a_time() {
    let project = fanalor_testkit::scratch_root();
    let assets = assets(&project);
    let count = READS_PER_FRAME + 6;
    let paths = sounds(&assets, "sounds", "seen", count, 16);
    let mut painter = Fake::drawing(&assets);
    let mut first = AssetThumbnails::default();
    for _ in 0..count {
        tick(&mut first, &mut painter, &paths);
    }
    assert_eq!(first.stats().drawn, count as u64);

    // Another session: all on disk, read over two frames.
    let mut painter = Fake::drawing(&assets);
    let mut second = AssetThumbnails::default();
    tick(&mut second, &mut painter, &paths);
    assert_eq!(second.stats().read, READS_PER_FRAME as u64);
    tick(&mut second, &mut painter, &paths);
    assert_eq!(second.stats().read, count as u64);
    assert!(painter.drawn.is_empty());
}

#[test]
fn a_thumbnail_unasked_for_long_enough_is_let_go_and_read_back_after() {
    let project = fanalor_testkit::scratch_root();
    let assets = assets(&project);
    let paths = sounds(&assets, "sounds", "scrolled", 1, 16);
    let mut painter = Fake::drawing(&assets);
    let mut thumbnails = AssetThumbnails::default();
    tick(&mut thumbnails, &mut painter, &paths);
    let id = tick(&mut thumbnails, &mut painter, &paths)[0].expect("shown");

    // Scrolled away: kept for KEEP_FRAMES updates after the last ask.
    for _ in 0..KEEP_FRAMES {
        tick(&mut thumbnails, &mut painter, &[]);
    }
    assert!(painter.freed.is_empty(), "still kept");
    tick(&mut thumbnails, &mut painter, &[]);
    assert_eq!(painter.freed, [id], "its id let go of");
    assert_eq!(thumbnails.stats().shown, 0);

    // Scrolled back: from disk, not drawn.
    tick(&mut thumbnails, &mut painter, &paths);
    assert_eq!(thumbnails.stats().read, 1);
    assert_eq!(painter.drawn.len(), 1);
}

#[test]
fn keys_past_a_frame_s_bytes_wait_for_the_next_frame() {
    let project = fanalor_testkit::scratch_root();
    let assets = assets(&project);
    // Each a little under a fifth of a frame's bytes: five keyed in the
    // first frame (the fifth crossing it), the sixth in the next.
    let size = HASH_BYTES_PER_FRAME / 5 + 1;
    let paths = sounds(&assets, "sounds", "large", 6, size);
    let mut painter = Fake::drawing(&assets);
    painter.device = false;
    let mut thumbnails = AssetThumbnails::default();
    let keyed = |t: &AssetThumbnails| {
        t.shown
            .values()
            .filter(|s| s.state != State::Unkeyed)
            .count()
    };

    tick(&mut thumbnails, &mut painter, &paths);
    assert_eq!(keyed(&thumbnails), 5);
    tick(&mut thumbnails, &mut painter, &paths);
    assert_eq!(keyed(&thumbnails), 6);
}

#[test]
fn a_thumbnail_whose_file_changed_is_drawn_again_not_read_from_disk() {
    let project = fanalor_testkit::scratch_root();
    let assets = assets(&project);
    let paths = sounds(&assets, "sounds", "changed", 1, 16);
    let mut painter = Fake::drawing(&assets);
    let mut thumbnails = AssetThumbnails::default();
    tick(&mut thumbnails, &mut painter, &paths);

    // The file the same, so its key is too and the disk holds a picture
    // under it — one drawn before the stores followed the change, maybe.
    thumbnails.file_changed(&paths[0]);
    tick(&mut thumbnails, &mut painter, &paths);
    let stats = thumbnails.stats();
    assert_eq!((stats.drawn, stats.read), (2, 0), "{stats:?}");
    assert_eq!(painter.drawn.len(), 2);
}
