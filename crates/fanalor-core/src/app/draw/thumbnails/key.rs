//! A thumbnail's key: its file's path and a hash over the contents of
//! every file its dependency walk holds — the name its picture is kept on
//! disk by. A file changed, added or gone changes the key, so a picture
//! drawn from an older state is never shown for a newer one.

use std::path::Path;

use fanalor_assets::AssetPath;

/// Bumped when what a thumbnail looks like changes — its size, a
/// generator's drawing — so every picture kept by an older build is drawn
/// again rather than shown.
const VERSION: u32 = 1;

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

/// `path`'s key over `files` (its walk, `path` first) read from `root`,
/// and how many bytes were read to make it. A file that will not read
/// counts as absent, so its arrival changes the key.
pub(super) fn key(root: &Path, path: &AssetPath, files: &[AssetPath]) -> (u64, u64) {
    let mut hash = Fnv::new();
    hash.bytes(&VERSION.to_le_bytes());
    hash.bytes(&super::SIZE.to_le_bytes());
    hash.field(path.as_str().as_bytes());
    let mut read = 0;
    for file in files {
        hash.field(file.as_str().as_bytes());
        match std::fs::read(root.join(file.as_str())) {
            Ok(bytes) => {
                hash.bytes(&[1]);
                hash.field(&bytes);
                read += bytes.len() as u64;
            }
            Err(_) => hash.bytes(&[0]),
        }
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
        let (absent, _) = key(&root, &path, &files);
        std::fs::write(root.join("b.png"), "x").expect("written");
        let (present, read) = key(&root, &path, &files);
        assert_eq!(read, 4);
        std::fs::write(root.join("b.png"), "y").expect("written");
        let (changed, _) = key(&root, &path, &files);
        assert_ne!(absent, present);
        assert_ne!(present, changed);
        assert_eq!(
            changed,
            key(&root, &path, &files).0,
            "the same files, the same key"
        );
    }
}
