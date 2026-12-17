//! The files a model reads beside itself, listed from its JSON: what a
//! tool that hashes everything a model's picture depends on follows.

use std::path::Path;

use fanalor_gltf::Limits;

use super::beside;
use super::outline::read_json;
use crate::path::AssetPath;

/// Every file the model at `path` under `root` names beside itself — its
/// buffers, then its images, each once — as asset paths, read from its
/// JSON alone ([`fanalor_gltf::files`]); none is opened. A URI that
/// climbs out of the root, or that no load would follow, is left out, as
/// no load reads it. The reason the model will not read otherwise.
pub fn read_model_files(
    root: &Path,
    path: &AssetPath,
    limits: &Limits,
) -> Result<Vec<AssetPath>, String> {
    let json = read_json(root, path, limits)?;
    let named = fanalor_gltf::files(&json, limits).map_err(|e| e.to_string())?;
    Ok(named
        .iter()
        .filter_map(|uri| beside::resolve(path, uri).ok())
        .collect())
}

#[cfg(test)]
mod tests {
    use fanalor_testkit::gltf::GltfBuilder;

    use super::*;

    #[test]
    fn a_model_lists_its_buffer_and_its_image_beside_it() {
        let root = fanalor_testkit::scratch_root();
        let mut builder = GltfBuilder::new();
        builder.add_image_uri("../textures/brick.png");
        builder.add_quad(None);
        std::fs::create_dir_all(root.join("models")).expect("folder");
        std::fs::write(
            root.join("models/quad.gltf"),
            builder.to_gltf_with_buffer_uri("quad.bin"),
        )
        .expect("written");
        let path = AssetPath::new("models/quad.gltf").expect("valid");

        let files = read_model_files(root.path(), &path, &Limits::DEFAULT).expect("listed");

        let named: Vec<&str> = files.iter().map(AssetPath::as_str).collect();
        assert_eq!(named, ["models/quad.bin", "textures/brick.png"]);
    }
}
