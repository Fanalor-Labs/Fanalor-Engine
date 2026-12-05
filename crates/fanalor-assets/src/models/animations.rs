//! A model's animations read through the asset funnel: what a clip inside
//! a model is made from, without its meshes or images.

use std::path::Path;

use fanalor_gltf::{AnimationFile, Limits};

use super::beside;
use crate::path::AssetPath;

/// What reading a model's animations gave: the file, or why it was
/// refused — and either way the files beside it that it named (its
/// buffers, read or missing), for a watcher to reload it by.
#[derive(Debug)]
pub struct AnimationsRead {
    /// The animations and the outline naming their nodes, or the reason.
    pub result: Result<AnimationFile, String>,
    /// The files beside the model it named, whatever their extension.
    pub dependencies: Vec<AssetPath>,
}

/// Reads the model at `path` under `root` — the disk, or the web build's
/// pack — and its animations ([`fanalor_gltf::animations`]), each buffer
/// beside it confined to the root and read with its size checked first,
/// as a model's meshes are read.
pub fn read_animations(root: &Path, path: &AssetPath, limits: &Limits) -> AnimationsRead {
    let mut dependencies = Vec::new();
    let bytes = match crate::fs::read_at_most(&root.join(path.as_str()), limits.file_bytes) {
        Ok(bytes) => bytes,
        Err(e) => {
            return AnimationsRead {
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
    let result = fanalor_gltf::animations(&bytes, limits, &mut fetch).map_err(|e| e.to_string());
    AnimationsRead {
        result,
        dependencies,
    }
}

#[cfg(test)]
mod tests {
    use fanalor_testkit::gltf::GltfBuilder;

    use super::*;

    #[test]
    fn a_models_animations_are_read_with_the_buffer_beside_it() {
        let root = fanalor_testkit::scratch_root();
        let mut builder = GltfBuilder::new();
        builder.add_node_json(r#"{"name":"Lid"}"#);
        let times = builder.add_scalars(&[0.0, 1.0]);
        let values = builder.add_vec3(&[[0.0; 3], [0.0, 1.0, 0.0]]);
        builder.add_animation_json(format!(
            r#"{{"name":"Open","samplers":[{{"input":{times},"output":{values}}}],
              "channels":[{{"sampler":0,"target":{{"node":0,"path":"translation"}}}}]}}"#
        ));
        std::fs::create_dir_all(root.join("models")).expect("folder");
        std::fs::write(
            root.join("models/box.gltf"),
            builder.to_gltf_with_buffer_uri("box.data"),
        )
        .expect("written");
        let path = AssetPath::new("models/box.gltf").expect("valid");

        let missing = read_animations(root.path(), &path, &Limits::DEFAULT);
        assert!(missing.result.is_err(), "the buffer is not there yet");
        let data = AssetPath::new("models/box.data").expect("valid");
        assert_eq!(missing.dependencies, vec![data.clone()], "watched for");

        std::fs::write(root.join("models/box.data"), builder.bin()).expect("written");
        let read = read_animations(root.path(), &path, &Limits::DEFAULT);
        let file = read.result.expect("read");
        assert_eq!(file.animations[0].name.as_deref(), Some("Open"));
        assert_eq!(file.animations[0].channels[0].sample(0.5)[1], 0.5);
        assert_eq!(read.dependencies, vec![data]);
    }
}
