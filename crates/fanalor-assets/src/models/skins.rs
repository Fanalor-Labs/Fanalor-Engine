//! A model's skins read through the asset funnel: the inverse bind
//! matrices a model's prefab gives its skinned meshes, which only its
//! buffers hold.

use std::path::Path;

use fanalor_gltf::{Limits, Skin};

use super::beside;
use crate::path::AssetPath;

/// What reading a model's skins gave: the skins, or why they were
/// refused — and either way the files beside the model it named (its
/// buffers, read or missing), for a watcher to read them again by.
#[derive(Debug)]
pub struct SkinsRead {
    /// The skins, or the reason.
    pub result: Result<Vec<Skin>, String>,
    /// The files beside the model it named, whatever their extension.
    pub dependencies: Vec<AssetPath>,
}

/// Reads the model at `path` under `root` — the disk, or the web build's
/// pack — and its skins ([`fanalor_gltf::skins`]): each buffer beside it
/// confined to the root and read with its size checked first, as a
/// model's meshes are read. A model with no skins reads no buffer.
pub fn read_skins(root: &Path, path: &AssetPath, limits: &Limits) -> SkinsRead {
    let mut dependencies = Vec::new();
    let bytes = match crate::fs::read_at_most(&root.join(path.as_str()), limits.file_bytes) {
        Ok(bytes) => bytes,
        Err(e) => {
            return SkinsRead {
                result: Err(format!("cannot be read: {e}")),
                dependencies,
            }
        }
    };
    let mut fetch = |uri: &str, allowed: usize| -> Result<Vec<u8>, String> {
        let at = beside::resolve(path, uri)?;
        // Named before it is read, so a missing one is watched for.
        dependencies.push(at.clone());
        crate::fs::read_at_most(&root.join(at.as_str()), allowed)
            .map_err(|e| format!("cannot be read: {e}"))
    };
    let result = fanalor_gltf::skins(&bytes, limits, &mut fetch).map_err(|e| e.to_string());
    SkinsRead {
        result,
        dependencies,
    }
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

        let bin = AssetPath::new("models/walker.bin").expect("valid");
        let missing = read_skins(root.path(), &path, &Limits::DEFAULT);
        let why = missing.result.expect_err("no buffer");
        assert!(why.contains("cannot be read"), "{why}");
        assert_eq!(missing.dependencies, vec![bin.clone()], "watched for");

        std::fs::write(root.join("models/walker.bin"), builder.bin()).expect("written");
        let read = read_skins(root.path(), &path, &Limits::DEFAULT);
        let skins = read.result.expect("read");
        assert_eq!(skins[0].joints, vec![walker.hip, walker.knee]);
        assert_eq!(skins[0].inverse_binds[1][13], -1.0);
        assert_eq!(read.dependencies, vec![bin]);
    }
}
