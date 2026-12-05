//! A store of assets that are one RON file each: animation clips, state
//! machines.
//!
//! The shape every store here has — read once per path, a stable handle,
//! an empty answer for what will not read, a reload under the same handle,
//! an atomic save — written once for any type that is a whole file, rather
//! than once per type. Prefabs keep their own store: a scene file is
//! versioned and spawned, not merely read.
//!
//! A type may also be read out of files of another format by its
//! [`Importer`] — a clip out of a glTF model, `hero.glb#Animation/Walk`.
//! Such a path is held, handed out and hot reloaded like a RON file's,
//! but never written: the file is its exporter's.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use fanalor_assets::{AssetPath, Assets, Handle};
use serde::de::DeserializeOwned;
use serde::Serialize;

mod error;
mod imported;
mod importer;

pub use error::{to_text, RonAssetError};
pub use importer::{Importer, NoImport};

/// An asset that is a whole RON file.
pub trait RonAsset: Serialize + DeserializeOwned + Default + 'static {
    /// What a log line calls one: "animation", "state machine".
    const KIND: &'static str;

    /// What reads one out of a file that is not its own RON — clips out
    /// of a glTF model — or [`NoImport`].
    type Importer: Importer<Self>;

    /// The value as its users can trust it, from what the file said —
    /// sorted, with what cannot be used dropped and warned about, naming
    /// `source`. As read, by default.
    fn checked(self, _source: &str) -> Self {
        self
    }
}

/// Reads `T`s from an asset root and hands out shared handles to them.
#[derive(Debug)]
pub struct RonStore<T: RonAsset> {
    root: PathBuf,
    store: Assets<T>,
    by_path: HashMap<AssetPath, Handle<T>>,
    importer: T::Importer,
}

impl<T: RonAsset> RonStore<T> {
    /// A store reading from under `root`, with nothing loaded yet.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            store: Assets::new(),
            by_path: HashMap::new(),
            importer: T::Importer::default(),
        }
    }

    /// The handle for `path`, reading it the first time.
    ///
    /// Infallible: a file that will not read logs once and is the empty
    /// value, in a slot of its own, so repairing the file is a reload of
    /// that handle.
    pub fn load(&mut self, path: &AssetPath) -> Handle<T> {
        if let Some(&handle) = self.by_path.get(path) {
            return handle;
        }
        let value = self.read(path).unwrap_or_else(|e| {
            log::warn!(
                "{} {}: {e}; it is empty until fixed",
                T::KIND,
                path.as_str()
            );
            T::default()
        });
        let handle = self.store.insert(value);
        self.by_path.insert(path.clone(), handle);
        handle
    }

    /// Re-reads `path` under its handle. Answers whether it was one this
    /// store had loaded and the new text read; a file that will not —
    /// truncated mid-save — keeps the value it had.
    ///
    /// A file the importer read — a model, a buffer one read, a model's
    /// settings — re-reads every asset loaded out of it, each under its
    /// handle; answers whether one was.
    pub fn reload(&mut self, path: &AssetPath) -> bool {
        if T::Importer::claims(path) {
            return T::Importer::source(path).is_some_and(|file| self.reload_imported(&file));
        }
        let Some(&handle) = self.by_path.get(path) else {
            return self.reload_imported(path);
        };
        let value = match self.read(path) {
            Ok(value) => value,
            Err(e) => {
                log::warn!("{} {}: {e}; keeping the one loaded", T::KIND, path.as_str());
                return false;
            }
        };
        *self.slot(handle) = value;
        log::info!("reloaded {}", path.as_str());
        true
    }

    /// The value `handle` names.
    pub fn get(&self, handle: Handle<T>) -> &T {
        self.store
            .get(handle)
            .expect("a RonStore never removes, so every handle it issued resolves")
    }

    /// The value `handle` names, to edit in place — seen by every user of
    /// it at once, and written with [`save`](Self::save).
    pub fn get_mut(&mut self, handle: Handle<T>) -> &mut T {
        self.slot(handle)
    }

    /// The handle `path` is cached to, if it has been loaded.
    pub fn by_path_handle(&self, path: &AssetPath) -> Option<Handle<T>> {
        self.by_path.get(path).copied()
    }

    /// Writes the value `path` holds to its file, pretty-printed, through a
    /// temporary file renamed over it — the watcher sees one change, and a
    /// crash mid-write leaves the old file. A path never loaded is loaded
    /// first (and so written as it reads).
    ///
    /// What is loaded is the [`checked`](RonAsset::checked) value: a save
    /// of it drops from the file what loading dropped. A type whose check
    /// drops what an author wrote saves through
    /// [`read_as_written`](Self::read_as_written) and
    /// [`write`](Self::write) instead.
    pub fn save(&mut self, path: &AssetPath) -> Result<(), RonAssetError> {
        let handle = self.load(path);
        let value = self.get(handle);
        self.write(path, value)
    }

    /// Writes `value` to `path`'s file as [`save`](Self::save) does,
    /// leaving what is loaded as it is; the watcher's reload reads it back.
    ///
    /// An imported path is refused ([`RonAssetError::Imported`]): writing
    /// RON beside a model under its animation's name would make a file
    /// nobody reads.
    pub fn write(&self, path: &AssetPath, value: &T) -> Result<(), RonAssetError> {
        if T::Importer::claims(path) {
            return Err(RonAssetError::Imported(path.clone()));
        }
        let text = to_text(value)?;
        let file = self.root.join(path.as_str());
        if let Some(parent) = file.parent() {
            std::fs::create_dir_all(parent).map_err(RonAssetError::Io)?;
        }
        let tmp = file.with_extension("ron.tmp");
        std::fs::write(&tmp, text).map_err(RonAssetError::Io)?;
        std::fs::rename(&tmp, &file).map_err(RonAssetError::Io)
    }

    /// What `path`'s file says, as written — not checked, so what loading
    /// would drop is still there, for a save that must keep it.
    pub fn read_as_written(&self, path: &AssetPath) -> Result<T, RonAssetError> {
        if T::Importer::claims(path) {
            return Err(RonAssetError::Imported(path.clone()));
        }
        let text = fanalor_assets::fs::read_to_string(&self.root.join(path.as_str()))
            .map_err(RonAssetError::Io)?;
        ron::from_str(&text).map_err(RonAssetError::Parse)
    }

    /// The directory every path is resolved against.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// How many assets are loaded.
    pub fn len(&self) -> usize {
        self.store.len()
    }

    /// Whether no asset is loaded.
    pub fn is_empty(&self) -> bool {
        self.store.is_empty()
    }

    fn slot(&mut self, handle: Handle<T>) -> &mut T {
        self.store
            .get_mut(handle)
            .expect("a RonStore never removes, so every handle it issued resolves")
    }

    /// What `path` loads as: the file — or what the importer reads out of
    /// another — checked.
    fn read(&mut self, path: &AssetPath) -> Result<T, RonAssetError> {
        if T::Importer::claims(path) {
            let value = self
                .importer
                .read(&self.root, path)
                .map_err(RonAssetError::Import)?;
            return Ok(value.checked(path.as_str()));
        }
        Ok(self.read_as_written(path)?.checked(path.as_str()))
    }
}
