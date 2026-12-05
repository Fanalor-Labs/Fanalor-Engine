//! A model's skins read through the asset funnel: the inverse bind
//! matrices a model's prefab gives its skinned meshes, which only its
//! buffers hold.

use std::path::Path;

use fanalor_gltf::{Limits, Skin};

use super::beside;
use crate::path::AssetPath;

/// Reads the model at `path` under `root` — the disk, or the web build's
/// pack — and its skins ([`fanalor_gltf::skins`]): each buffer beside it
/// confined to the root and read with its size checked first, as a
/// model's meshes are read. A model with no skins reads no buffer. The
/// reason it will not read, or is refused, otherwise.
pub fn read_skins(root: &Path, path: &AssetPath, limits: &Limits) -> Result<Vec<Skin>, String> {
    let bytes = crate::fs::read_at_most(&root.join(path.as_str()), limits.file_bytes)
        .map_err(|e| format!("cannot be read: {e}"))?;
    let mut fetch = |uri: &str, allowed: usize| -> Result<Vec<u8>, String> {
        let at = beside::resolve(path, uri)?;
        crate::fs::read_at_most(&root.join(at.as_str()), allowed)
            .map_err(|e| format!("cannot be read: {e}"))
    };
    fanalor_gltf::skins(&bytes, limits, &mut fetch).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use fanalor_testkit::gltf::GltfBuilder;

    use super::*;

    #[test]
    fn a_models_skins_are_read_with_the_buffer_beside_it() {
        let root = fanalor_testkit::scratch_root();
        let mut builder = GltfBuilder::new();
        let walker = builder.add_walker(None);
        std::fs::create_dir_all(root.join("models")).expect("folder");
        std::fs::write(
            root.join("models/walker.gltf"),
            builder.to_gltf_with_buffer_uri("walker.bin"),
        )
        .expect("written");
        let path = AssetPath::new("models/walker.gltf").expect("valid");

        let missing = read_skins(root.path(), &path, &Limits::DEFAULT).expect_err("no buffer");
        assert!(missing.contains("cannot be read"), "{missing}");

        std::fs::write(root.join("models/walker.bin"), builder.bin()).expect("written");
        let skins = read_skins(root.path(), &path, &Limits::DEFAULT).expect("read");
        assert_eq!(skins[0].joints, vec![walker.hip, walker.knee]);
        assert_eq!(skins[0].inverse_binds[1][13], -1.0);
    }
}
