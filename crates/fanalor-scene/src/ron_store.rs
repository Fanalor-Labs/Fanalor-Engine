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
use std::fmt;
use std::path::{Path, PathBuf};

use fanalor_assets::{AssetPath, Assets, Handle};
use serde::de::DeserializeOwned;
use serde::Serialize;

mod importer;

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

/// Why a file could not be read or written.
#[derive(Debug)]
pub enum RonAssetError {
    /// The file could not be read or written.
    Io(std::io::Error),
    /// The text is not valid RON for the type.
    Parse(ron::error::SpannedError),
    /// The value could not be turned into RON.
    Serialize(ron::Error),
    /// The path names an asset inside another file — a model's animation
    /// — which is that file's exporter's, never written here.
    Imported(AssetPath),
    /// The importer could not read the asset out of its file: why.
    Import(String),
}

impl fmt::Display for RonAssetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "i/o failed: {e}"),
            Self::Parse(e) => write!(f, "not valid RON: {e}"),
            Self::Serialize(e) => write!(f, "could not be written: {e}"),
            Self::Imported(path) => write!(
                f,
                "{} is inside another file, which is its exporter's: it is read, never written",
                path.as_str()
            ),
            Self::Import(reason) => f.write_str(reason),
        }
    }
}

impl std::error::Error for RonAssetError {}

/// `value` as [`RonStore::write`] puts it in its file: what a save of it
/// would make, for a caller comparing a file with that.
pub fn to_text<T: Serialize>(value: &T) -> Result<String, RonAssetError> {
    ron::ser::to_string_pretty(value, fanalor_assets::pretty_ron())
        .map_err(RonAssetError::Serialize)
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

    /// Re-reads every asset loaded out of a source a change to `file`
    /// changes. A source that will not read now keeps what was loaded.
    fn reload_imported(&mut self, file: &AssetPath) -> bool {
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
