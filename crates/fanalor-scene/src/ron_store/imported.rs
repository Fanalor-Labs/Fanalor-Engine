//! A store's assets read out of files of another format: their reload,
//! and the importer that reads them.

use std::path::Path;

use fanalor_assets::{AssetPath, Handle};

use super::{Importer, RonAsset, RonStore};

impl<T: RonAsset> RonStore<T> {
    /// Re-reads every asset loaded out of a source a change to `file`
    /// changes. A source that will not read now keeps what was loaded.
    pub(super) fn reload_imported(&mut self, file: &AssetPath) -> bool {
        let sources = self.importer.changed(file);
        if sources.is_empty() {
            return false;
        }
        let affected: Vec<(AssetPath, Handle<T>)> = self
            .by_path
            .iter()
            .filter(|(path, _)| {
                T::Importer::claims(path)
                    && T::Importer::source(path).is_some_and(|s| sources.contains(&s))
            })
            .map(|(path, handle)| (path.clone(), *handle))
            .collect();
        let mut any = false;
        for (path, handle) in affected {
            match self.importer.read(&self.root, &path) {
                Ok(value) => {
                    *self.slot(handle) = value.checked(path.as_str());
                    log::info!("reloaded {}", path.as_str());
                    any = true;
                }
                Err(e) => {
                    log::warn!("{} {}: {e}; keeping the one loaded", T::KIND, path.as_str());
                }
            }
        }
        any
    }

    /// Whether `path` names an asset read out of another file — a model's
    /// animation — which is shown, played and reloaded, but never saved.
    pub fn is_imported(&self, path: &AssetPath) -> bool {
        T::Importer::claims(path)
    }

    /// What reads the imported assets: for a caller listing what a source
    /// holds (a model's animations).
    pub fn importer(&self) -> &T::Importer {
        &self.importer
    }

    /// What reads the imported assets, mutably, with the root it reads
    /// under: for a caller asking a source not yet read what it holds.
    pub fn importer_mut(&mut self) -> (&Path, &mut T::Importer) {
        (&self.root, &mut self.importer)
    }

    /// The files read beside imported sources since the last call — a
    /// model's buffers — for a watcher filtering by extension to be told
    /// of, so writing one reloads what was read out of its model.
    pub fn take_new_dependencies(&mut self) -> Vec<AssetPath> {
        self.importer.take_new_dependencies()
    }
}
