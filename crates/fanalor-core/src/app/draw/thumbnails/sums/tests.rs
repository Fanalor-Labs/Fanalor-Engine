use super::*;

fn path(p: &str) -> AssetPath {
    AssetPath::new(p).expect("valid")
}

#[test]
fn bytes_split_anywhere_sum_the_same_and_one_changed_does_not() {
    let bytes: Vec<u8> = (0..1000u32).map(|i| (i * 7 % 251) as u8).collect();
    let whole = {
        let mut w = Words::new();
        w.write(&bytes);
        w.finish()
    };
    for cut in [0, 1, 7, 8, 9, 500, 999] {
        let mut w = Words::new();
        w.write(&bytes[..cut]);
        w.write(&bytes[cut..]);
        assert_eq!(w.finish(), whole, "cut at {cut}");
    }
    let mut changed = bytes.clone();
    changed[613] ^= 1;
    let mut w = Words::new();
    w.write(&changed);
    assert_ne!(w.finish(), whole);
    let mut shorter = Words::new();
    shorter.write(&bytes[..999]);
    assert_ne!(shorter.finish(), whole, "a byte gone");
}

#[test]
fn a_file_is_read_once_until_it_changes_or_is_forgotten() {
    let root = fanalor_testkit::scratch_root();
    std::fs::write(root.join("shared.png"), vec![3u8; 5000]).expect("written");
    let shared = path("shared.png");
    let mut sums = FileSums::default();
    let (first, read) = sums.of(&root, &shared);
    assert_eq!(read, 5000);
    assert_eq!(sums.of(&root, &shared), (first, 0), "known: not read again");
    sums.forget(&shared);
    assert_eq!(
        sums.of(&root, &shared),
        (first, 5000),
        "forgotten: read again"
    );
    std::fs::write(root.join("shared.png"), vec![4u8; 5001]).expect("written");
    let (changed, read) = sums.of(&root, &shared);
    assert_eq!(read, 5001, "its length changed: read again");
    assert_ne!(changed, first);
}

#[test]
fn what_is_no_regular_file_is_absent_and_never_read() {
    let root = fanalor_testkit::scratch_root();
    std::fs::create_dir_all(root.join("folder.png")).expect("a folder");
    let mut sums = FileSums::default();
    assert_eq!(sums.of(&root, &path("folder.png")), (ABSENT, 0));
    assert_eq!(sums.of(&root, &path("missing.png")), (ABSENT, 0));
    #[cfg(unix)]
    {
        // Read as a file it never ends: summing it would hang.
        std::os::unix::fs::symlink("/dev/zero", root.join("zero.png")).expect("linked");
        assert_eq!(sums.of(&root, &path("zero.png")), (ABSENT, 0));
    }
}

#[test]
fn a_file_past_the_limit_is_summed_by_its_length_and_time_unread() {
    let root = fanalor_testkit::scratch_root();
    let big = std::fs::File::create(root.join("big.wav")).expect("made");
    // Sparse: no 16 MiB written.
    big.set_len(READ_LIMIT + 1).expect("sized");
    let mut sums = FileSums::default();
    let (sum, read) = sums.of(&root, &path("big.wav"));
    assert_ne!(sum, ABSENT);
    assert_eq!(read, 0);
    big.set_len(READ_LIMIT + 2).expect("sized");
    assert_ne!(
        sums.of(&root, &path("big.wav")).0,
        sum,
        "its length changed"
    );
}
