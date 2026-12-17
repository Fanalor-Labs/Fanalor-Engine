//! A thumbnail's key: the engine's version, its file's path and a sum
//! of every file its dependency walk holds (`sums.rs`) — the name its
//! picture is kept on disk by. A file changed, added or gone changes the
//! key, so a picture drawn from an older state is never shown for a
//! newer one; so does another build of the engine, whose drawing may
//! differ.

use std::path::Path;

use fanalor_assets::AssetPath;

use super::sums::FileSums;

/// Bumped when what a thumbnail looks like changes between two builds of
/// one engine version — a generator's drawing (`sky.rs`, `waveform.rs`,
/// `face.rs`), the framing (`world3d/framed/framing.rs`,
/// `side_world/flat.rs`), a side world's preview light or look
/// (`world3d/framed.rs`) — so every picture kept before is drawn again
/// rather than shown. A release changes every key by itself
/// (`CARGO_PKG_VERSION`).
const VERSION: u32 = 2;

/// FNV-1a, 64 bits: the same number for the same bytes on every machine
/// and every build, which `std`'s hasher does not promise — a key names a
/// file kept from one session to the next.
#[derive(Debug, Clone, Copy)]
struct Fnv(u64);

impl Fnv {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;

    fn new() -> Self {
        Self(Self::OFFSET)
    }

    fn bytes(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.0 = (self.0 ^ u64::from(byte)).wrapping_mul(Self::PRIME);
        }
    }

    /// A length first, so two fields cannot run into one another: `ab`
    /// then `c` is not `a` then `bc`.
    fn field(&mut self, bytes: &[u8]) {
        self.bytes(&(bytes.len() as u64).to_le_bytes());
        self.bytes(bytes);
    }
}

/// `path`'s key over `files` (its walk, `path` first) read from `root`
/// through `sums`, and how many bytes were read to make it. A file that is
/// not there counts as absent, so its arrival changes the key.
pub(super) fn key(
    root: &Path,
    path: &AssetPath,
    files: &[AssetPath],
    sums: &mut FileSums,
) -> (u64, u64) {
    let mut hash = Fnv::new();
    hash.bytes(&VERSION.to_le_bytes());
    hash.field(env!("CARGO_PKG_VERSION").as_bytes());
    hash.bytes(&super::SIZE.to_le_bytes());
    hash.field(path.as_str().as_bytes());
    let mut read = 0;
    for file in files {
        hash.field(file.as_str().as_bytes());
        let (sum, bytes) = sums.of(root, file);
        hash.bytes(&sum.to_le_bytes());
        read += bytes;
    }
    (hash.0, read)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fnv_matches_its_published_vectors() {
        let of = |text: &str| {
            let mut hash = Fnv::new();
            hash.bytes(text.as_bytes());
            hash.0
        };
        assert_eq!(of(""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(of("a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(of("foobar"), 0x85944171f73967e8);
    }

    #[test]
    fn a_file_changed_added_or_removed_changes_the_key() {
        let root = fanalor_testkit::scratch_root();
        let path = AssetPath::new("a.prefab.ron").expect("valid");
        let image = AssetPath::new("b.png").expect("valid");
        std::fs::write(root.join("a.prefab.ron"), "one").expect("written");
        let files = [path.clone(), image.clone()];
        let key = |sums: &mut FileSums| key(&root, &path, &files, sums);
        let mut sums = FileSums::default();
        let (absent, _) = key(&mut sums);
        std::fs::write(root.join("b.png"), "x").expect("written");
        let (present, read) = key(&mut FileSums::default());
        assert_eq!(read, 4);
        std::fs::write(root.join("b.png"), "yy").expect("written");
        let (changed, _) = key(&mut FileSums::default());
        assert_ne!(absent, present);
        assert_ne!(present, changed);
        assert_eq!(
            changed,
            key(&mut FileSums::default()).0,
            "the same files, the same key"
        );
    }

    #[test]
    fn a_file_two_thumbnails_share_is_read_for_the_first_alone() {
        let root = fanalor_testkit::scratch_root();
        std::fs::write(root.join("one.prefab.ron"), "1").expect("written");
        std::fs::write(root.join("two.prefab.ron"), "22").expect("written");
        std::fs::write(root.join("atlas.png"), vec![0u8; 1000]).expect("written");
        let at = |p: &str| AssetPath::new(p).expect("valid");
        let (one, two, atlas) = (at("one.prefab.ron"), at("two.prefab.ron"), at("atlas.png"));
        let mut sums = FileSums::default();
        let (_, first) = key(&root, &one, &[one.clone(), atlas.clone()], &mut sums);
        let (_, second) = key(&root, &two, &[two.clone(), atlas.clone()], &mut sums);
        assert_eq!((first, second), (1001, 2), "the atlas read once");
    }
}
