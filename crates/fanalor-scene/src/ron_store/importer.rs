//! Reading a store's assets out of files of another format: the trait,
//! and the importer of a type read from RON alone.

use std::fmt;
use std::path::Path;

use fanalor_assets::AssetPath;

/// Reads assets a [`RonStore`] holds out of files of another format — a
/// clip out of a glTF model — and says which of them a changed file
/// changes, so they hot reload as RON files do.
pub trait Importer<T>: Default + fmt::Debug {
    /// Whether `path` names an asset this reads, rather than a RON file.
    fn claims(path: &AssetPath) -> bool;

    /// The file a claimed `path` is read out of: `hero.glb` for
    /// `hero.glb#Animation0`.
    fn source(path: &AssetPath) -> Option<AssetPath>;

    /// The asset `path` names under `root`, or why it cannot be read.
    fn read(&mut self, root: &Path, path: &AssetPath) -> Result<T, String>;

    /// The source files whose assets a change to `file` changes — `file`
    /// itself, a model a buffer `file` is belongs to, the model `file`
    /// holds the settings of — each forgotten, so the next read of it is
    /// fresh. Empty for a file it has not read.
    fn changed(&mut self, file: &AssetPath) -> Vec<AssetPath>;

    /// The files it read beside a source since the last call (a model's
    /// buffers, whatever their extension), for a watcher to be told of.
    fn take_new_dependencies(&mut self) -> Vec<AssetPath>;
}

/// The importer of a type read from RON files alone.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoImport;

impl<T> Importer<T> for NoImport {
    fn claims(_path: &AssetPath) -> bool {
        false
    }

    fn source(_path: &AssetPath) -> Option<AssetPath> {
        None
    }

    fn read(&mut self, _root: &Path, path: &AssetPath) -> Result<T, String> {
        Err(format!("{} is not imported", path.as_str()))
    }

    fn changed(&mut self, _file: &AssetPath) -> Vec<AssetPath> {
        Vec::new()
    }

    fn take_new_dependencies(&mut self) -> Vec<AssetPath> {
        Vec::new()
    }
}
