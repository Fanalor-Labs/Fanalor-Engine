use super::*;

fn scratch() -> fanalor_testkit::Scratch {
    fanalor_testkit::Scratch::new("fanalor-new-game")
}

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A scratch workspace holding the engine assets either dimension copies.
fn scratch_workspace() -> fanalor_testkit::Scratch {
    let root = scratch();
    for path in COPIED.iter().chain(&COPIED_2D) {
        let to = root.join("assets").join(path);
        std::fs::create_dir_all(to.parent().expect("a folder")).expect("dir");
        std::fs::copy(workspace().join("assets").join(path), to).expect("the engine's asset");
    }
    root
}

fn read(dir: &Path, path: &str) -> String {
    std::fs::read_to_string(dir.join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// FNV-1a, 64 bits: a digest that is the same on every platform and every
/// toolchain, unlike `DefaultHasher`'s.
pub(super) fn digest(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

mod both;
mod names;
mod rust_names;
mod taken;
mod three_d;
mod two_d;
