//! The disk cache: a picture kept and read back, a corrupt one redrawn
//! and said once, a folder past its limit trimmed oldest first, a read
//! marking its picture shown, and what is no picture of ours not read.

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

#[test]
fn a_read_marks_the_picture_shown_now_on_disk() {
    let root = fanalor_testkit::scratch_root();
    let dir = root.join("thumbnails");
    let mut cache = DiskCache::new(dir.clone(), LIMIT);
    cache.write(9, &picture([5, 6, 7, 255]));
    let file = dir.join(format!("{:016x}.png", 9));
    let long_ago = SystemTime::now() - Duration::from_secs(24 * 3600);
    std::fs::File::options()
        .write(true)
        .open(&file)
        .and_then(|f| f.set_modified(long_ago))
        .expect("dated");

    // A new session, so the time is the file's, not one remembered.
    let mut again = DiskCache::new(dir, LIMIT);
    assert!(matches!(again.read(9), Kept::Picture(_)));

    let shown = std::fs::metadata(&file)
        .and_then(|m| m.modified())
        .expect("its time");
    assert!(
        shown > long_ago + Duration::from_secs(3600),
        "the next session lets go of it last"
    );
}

#[test]
fn a_file_larger_than_a_thumbnail_is_not_read() {
    let root = fanalor_testkit::scratch_root();
    let dir = root.join("thumbnails");
    std::fs::create_dir_all(&dir).expect("the folder");
    let file = dir.join(format!("{:016x}.png", 3));
    let mut png = Vec::new();
    image::write_buffer_with_format(
        &mut std::io::Cursor::new(&mut png),
        &picture([1, 1, 1, 255]),
        SIZE,
        SIZE,
        image::ExtendedColorType::Rgba8,
        image::ImageFormat::Png,
    )
    .expect("encoded");
    // A real picture, padded past what one is ever written as.
    png.resize((MOST_BYTES + 1) as usize, 0);
    std::fs::write(&file, png).expect("written");

    let mut cache = DiskCache::new(dir, LIMIT);
    assert_eq!(cache.read(3), Kept::Corrupt);
    assert!(!file.exists());
}

#[test]
fn a_write_leaves_no_partial_file_and_old_partials_are_swept() {
    let root = fanalor_testkit::scratch_root();
    let dir = root.join("thumbnails");
    std::fs::create_dir_all(&dir).expect("the folder");
    let old = dir.join(format!("{:016x}.png.1.0.tmp", 4));
    let fresh = dir.join(format!("{:016x}.png.2.0.tmp", 4));
    std::fs::write(&old, b"cut short").expect("written");
    std::fs::write(&fresh, b"being written").expect("written");
    std::fs::File::options()
        .write(true)
        .open(&old)
        .and_then(|f| f.set_modified(SystemTime::now() - 2 * STALE_PARTIAL))
        .expect("dated");

    let mut cache = DiskCache::new(dir.clone(), LIMIT);
    cache.write(4, &picture([9, 9, 9, 255]));

    assert!(!old.exists(), "a write cut short long ago is swept");
    assert!(fresh.exists(), "one another editor may be making stays");
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .expect("listed")
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(
        names,
        [format!("{:016x}.png", 4), format!("{:016x}.png.2.0.tmp", 4)]
    );
}
