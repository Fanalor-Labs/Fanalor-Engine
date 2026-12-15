//! A glTF model in a scene: a prefab whose file is generated from the
//! model's outline — Unity's model prefab, Godot's imported scene.
//!
//! The prefab store reads `models/crate.glb` as it reads a `.ron` prefab,
//! but through [`scene_file`]: the model's node tree as records, under a
//! root named after the file, each record's id from its node's path
//! ([`record_path`]). Everything stage 64 built then works unchanged: an
//! instance follows its file on re-import, keeping what it overrides; a
//! node the file lost takes its part with it, and what that part
//! overrode is reported ([`SyncReport::lost`](crate::prefab::SyncReport)).
//! Its entities' ids are derived from the instance root's and the record
//! ([`SceneId::derived`](crate::SceneId::derived)), so they sort among
//! their instance.
//!
//! A node may be named for collision (stage 174): Godot's suffixes
//! (`-col`, `-convcol`, `-colonly`, `-convcolonly`) and Unreal's prefixes
//! (`UCX_`, `UBX_`, `USP_`, `UCP_`) make its colliders, unless the import
//! settings' `collision_names` is off.
//!
//! The model's import settings (`crate.glb.import.ron`,
//! [`ModelImport`](fanalor_assets::ModelImport)) are read with it: saving
//! them re-reads the model and re-syncs every instance, as a prefab's save
//! does.

mod collision_name;
mod node_names;
mod parts;
pub mod record_path;
mod records;
mod write_import;

use fanalor_assets::AssetPath;

pub(crate) use node_names::NodeNames;
pub use parts::{insert_camera, insert_light, PHOTOMETRIC_K};
pub use record_path::record_id;
pub use records::{colliders_from_names, model_name, scene_file, IMPORT_NAME};
pub use write_import::write_import;

/// Whether `path` is a model file a prefab can be read from: a `.gltf` or
/// a `.glb`.
pub fn is_model(path: &AssetPath) -> bool {
    fanalor_assets::watch::is_model(path.as_str())
}

#[cfg(test)]
mod tests;
