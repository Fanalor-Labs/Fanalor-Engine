//! The disk cache: a picture kept and read back, a corrupt one redrawn
//! and said once, and a folder past its limit trimmed oldest first.

use std::time::{Duration, SystemTime};

use super::*;

/// A picture of `rgba` everywhere.
fn picture(rgba: [u8; 4]) -> Vec<u8> {
    rgba.repeat((SIZE * SIZE) as usize)
}

#[test]
fn a_kept_picture_reads_back_as_written() {
    let root = fanalor_testkit::scratch_root();
    let mut cache = DiskCache::new(root.join("thumbnails"), LIMIT);
    assert_eq!(cache.read(7), Kept::Missing);
    let written = picture([10, 200, 30, 128]);
    cache.write(7, &written);
    assert_eq!(cache.read(7), Kept::Picture(written.clone()));
    // A new session reads the folder afresh.
    let mut again = DiskCache::new(root.join("thumbnails"), LIMIT);
    assert_eq!(again.read(7), Kept::Picture(written));
}

#[test]
fn a_corrupt_file_is_said_once_removed_and_missing_after() {
    crate::logging::init_captured();
    let mut logs = crate::logging::capture();
    let root = fanalor_testkit::scratch_root();
    let dir = root.join("thumbnails");
    std::fs::create_dir_all(&dir).expect("the folder");
    let key = 0x00ab_cdef_0123_4567;
    let file = dir.join(format!("{key:016x}.png"));
    std::fs::write(&file, b"not a png at all").expect("written");
    let small = dir.join(format!("{:016x}.png", key + 1));
    let mut png = Vec::new();
    image::write_buffer_with_format(
        &mut std::io::Cursor::new(&mut png),
        &[0u8; 16],
        2,
        2,
        image::ExtendedColorType::Rgba8,
        image::ImageFormat::Png,
    )
    .expect("encoded");
    std::fs::write(&small, png).expect("written");
    let mut cache = DiskCache::new(dir.clone(), LIMIT);

    assert_eq!(cache.read(key), Kept::Corrupt);
    assert_eq!(cache.read(key), Kept::Missing, "removed, so missing after");
    assert_eq!(
        cache.read(key + 1),
        Kept::Corrupt,
        "the wrong size is corrupt too"
    );
    assert!(!file.exists() && !small.exists());
    let said = logs
        .drain()
        .into_iter()
        .filter(|l| l.message.contains(&dir.display().to_string()))
        .count();
    assert_eq!(said, 2, "once for each corrupt file");
}

#[test]
fn past_its_limit_the_least_recently_shown_go_until_it_is_under() {
    let root = fanalor_testkit::scratch_root();
    let dir = root.join("thumbnails");
    std::fs::create_dir_all(&dir).expect("the folder");
    // Ten files of 8 MB, sparse, shown a minute apart: 80 MB.
    let start = SystemTime::now() - Duration::from_secs(3600);
    let eight = 8 * 1024 * 1024;
    for n in 0..10u64 {
        let file = std::fs::File::create(dir.join(format!("{n:016x}.png"))).expect("made");
        file.set_len(eight).expect("sized");
        file.set_modified(start + Duration::from_secs(60 * n))
            .expect("dated");
    }
    let mut cache = DiskCache::new(dir.clone(), LIMIT);
    assert_eq!(cache.bytes(), 10 * eight);

    cache.write(100, &picture([1, 2, 3, 255]));

    let kept: Vec<u64> = (0..10)
        .filter(|n| dir.join(format!("{n:016x}.png")).exists())
        .collect();
    assert!(cache.bytes() <= LIMIT, "{} bytes kept", cache.bytes());
    assert!(
        dir.join(format!("{:016x}.png", 100)).exists(),
        "the new one stays"
    );
    // 80 MB and the new picture: the three oldest go, the rest stay.
    assert_eq!(kept, (3..10).collect::<Vec<_>>());
}
