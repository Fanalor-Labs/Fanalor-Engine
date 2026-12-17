//! Asset thumbnails drawn per kind and kept on disk (stage 183): a
//! scene's, a prefab's and a model's drawn alone through a side world
//! (`app/side_world.rs`), a surface material on a sphere and a sprite
//! material on a quad the same way; a sky's panorama tone-mapped small,
//! a sound's waveform and a font's "Aa" made on the CPU.
//!
//! Godot's `EditorResourcePreview` shape: a generator per kind, a cache
//! in the editor's folder keyed by the file. Ours keys a picture by the
//! file's path and a hash over everything its dependency walk reads
//! (`walk.rs`, `key.rs`), so an edit to an image a nested prefab's model
//! uses redraws exactly the thumbnails that show it. Decision
//! `docs/decisions/183-a-thumbnail-is-drawn-per-kind-and-kept-on-disk.md`.
//!
//! A panel asks during the layout ([`AssetThumbnails::ask`]); before the
//! next layout ([`AssetThumbnails::update`]) each asked for is keyed,
//! read from the disk cache if it is there — [`READS_PER_FRAME`] a frame
//! — and the first that is not is drawn: [`DRAWS_PER_FRAME`] a frame,
//! whatever its kind, so a folder of prefabs is spread over frames.

mod cache;
mod face;
mod key;
mod painter;
mod pixels;
mod sky;
mod stats;
mod sums;
mod update;
mod walk;
mod waveform;
mod world;

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use fanalor_assets::browse::EntryKind;
use fanalor_assets::AssetPath;

use self::cache::DiskCache;
use self::sums::FileSums;
use crate::ui::TextureId;

pub use stats::ThumbnailStats;

/// A thumbnail's side, in pixels: what is drawn and kept.
pub(in crate::app) const SIZE: u32 = 128;

/// Where thumbnails are kept, from the project's folder — the asset
/// root's parent, where `build.ron` is.
pub const CACHE_DIR: &str = ".fanalor/thumbnails";

/// The most thumbnails drawn in one frame: each may spawn a scene.
pub(in crate::app) const DRAWS_PER_FRAME: u64 = 1;

/// Frames a thumbnail is kept in memory unasked for: a folder scrolled
/// away, then back. Then its texture and its UI id go; its picture stays
/// on disk.
const KEEP_FRAMES: u64 = 120;

/// The most bytes read for keys in one frame, past the first key: a
/// folder of large models is keyed over frames, not in one stall. A file
/// is read at most [`sums::READ_LIMIT`] and once a session, so the first
/// key is bounded too.
const HASH_BYTES_PER_FRAME: u64 = 32 * 1024 * 1024;

/// The most pictures read from the disk cache in one frame: a folder of a
/// thousand seen before arrives over frames, not in one stall. More than
/// a browser's panel shows at once.
const READS_PER_FRAME: usize = 64;

/// How many draws of one thumbnail may come back with nothing — a side
/// world that would not draw, a read-back that failed — before it is
/// given up on for the session, said once.
const TRIES: u32 = 30;

/// What a file's thumbnail is drawn by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum Kind {
    /// A scene, a prefab or a model, drawn alone.
    World,
    /// A material: a surface's on a sphere, a sprite's on a quad.
    Material,
    /// A panorama sky.
    Sky,
    /// A sound, or a clip's settings naming one.
    Sound,
    /// A font.
    Face,
}

impl Kind {
    /// How `path`'s thumbnail is drawn; `None` for a file with none — a
    /// texture or an atlas is its own picture, an animation keeps its
    /// badge.
    pub(in crate::app) fn of(path: &AssetPath) -> Option<Self> {
        Some(match EntryKind::of_file(path.as_str()) {
            EntryKind::Scene | EntryKind::Model => Self::World,
            EntryKind::Material => Self::Material,
            EntryKind::Panorama => Self::Sky,
            EntryKind::Clip => Self::Sound,
            EntryKind::Font => Self::Face,
            _ => return None,
        })
    }
}

/// A picture shown: what holds it (its texture) and the UI's id for it.
pub(in crate::app) struct Picture {
    /// Kept alive while the UI draws it: the painter's texture.
    pub _kept: Box<dyn std::any::Any>,
    /// What the UI draws it by.
    pub id: TextureId,
}

/// Where a thumbnail is in being made.
#[derive(Debug, Clone, PartialEq)]
enum State {
    /// Its files not walked yet, or one changed since.
    Unkeyed,
    /// Walked and hashed; `read` once the disk cache was asked.
    Keyed {
        files: Vec<AssetPath>,
        key: u64,
        read: bool,
    },
    /// Shown for these files.
    Done { files: Vec<AssetPath>, key: u64 },
    /// Not drawn for these files, said once: its badge is shown until one
    /// of them changes — not after a lost device, nor when asked again.
    Failed { files: Vec<AssetPath> },
}

impl State {
    /// The files it was keyed from.
    fn files(&self) -> &[AssetPath] {
        match self {
            Self::Unkeyed => &[],
            Self::Keyed { files, .. } | Self::Done { files, .. } | Self::Failed { files } => files,
        }
    }
}

/// One file's thumbnail.
struct Shown {
    kind: Kind,
    /// The picture last made: kept while a newer one is made.
    picture: Option<Picture>,
    state: State,
    /// The frame it was last asked for in.
    asked: u64,
    /// Where in that frame's asks: the layout's order, drawn first first.
    order: u64,
    /// Draws that came back with nothing, since it last changed.
    tries: u32,
    /// A file of its walk changed since it was last drawn: drawn again
    /// rather than read from disk, where a picture drawn before its
    /// stores followed the change may have been kept under the new key.
    redraw: bool,
}

/// Every thumbnail asked for, and the disk cache they are kept in.
#[derive(Default)]
pub(in crate::app) struct AssetThumbnails {
    shown: HashMap<AssetPath, Shown>,
    /// Counts the updates.
    frame: u64,
    /// Counts the asks: each one's [`Shown::order`].
    asks: u64,
    cache: Option<DiskCache>,
    /// Every file read for a key this session.
    sums: FileSums,
    stats: ThumbnailStats,
}

impl std::fmt::Debug for AssetThumbnails {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AssetThumbnails")
            .field("shown", &self.shown.len())
            .field("stats", &self.stats)
            .finish()
    }
}

/// The disk cache's folder for the asset root `root`: in the project's
/// folder, its parent.
pub(in crate::app) fn cache_dir(root: &Path) -> PathBuf {
    root.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
        .join(CACHE_DIR)
}

impl AssetThumbnails {
    /// Asks for `path`'s thumbnail this frame; the id to show it by, once
    /// there is a picture. `None`, and nothing asked, for a file whose
    /// kind has none ([`Kind::of`]). A tile asks every frame it is on
    /// screen: one map lookup, no allocation, once it is known.
    pub fn ask(&mut self, path: &AssetPath) -> Option<TextureId> {
        let frame = self.frame;
        if let Some(shown) = self.shown.get_mut(path) {
            if shown.asked != frame {
                shown.asked = frame;
                shown.order = self.asks;
                self.asks += 1;
            }
            self.stats.first_asked.get_or_insert(frame);
            return shown.picture.as_ref().map(|p| p.id);
        }
        let kind = Kind::of(path)?;
        self.stats.first_asked.get_or_insert(frame);
        self.shown.insert(
            path.clone(),
            Shown {
                kind,
                picture: None,
                state: State::Unkeyed,
                asked: frame,
                order: self.asks,
                tries: 0,
                redraw: false,
            },
        );
        self.asks += 1;
        None
    }

    /// The file at `path` changed: every thumbnail whose walk holds it is
    /// keyed again and drawn again — not read from disk, where a picture
    /// drawn while the stores still held the old file (inside the
    /// watcher's wait) may have been kept under the new key. A failed one
    /// is tried again. The old picture is shown until then.
    pub fn file_changed(&mut self, path: &AssetPath) {
        self.sums.forget(path);
        for (file, shown) in &mut self.shown {
            if file == path || shown.state.files().contains(path) {
                shown.state = State::Unkeyed;
                shown.tries = 0;
                shown.redraw = true;
            }
        }
    }

    /// Lets go of every texture after the device was lost
    /// (`app/recovery.rs`), freeing their ids through `free`: each is read
    /// from the disk cache again when next asked for, without a walk. A
    /// failed one stays failed.
    pub fn forget_gpu(&mut self, free: &mut dyn FnMut(TextureId)) {
        for shown in self.shown.values_mut() {
            if let Some(picture) = shown.picture.take() {
                free(picture.id);
            }
            if let State::Done { files, key } = &shown.state {
                shown.state = State::Keyed {
                    files: files.clone(),
                    key: *key,
                    read: false,
                };
            }
        }
    }

    /// What has been made so far, for a tool or a test.
    pub fn stats(&self) -> ThumbnailStats {
        ThumbnailStats {
            shown: self.shown.values().filter(|s| s.picture.is_some()).count(),
            ..self.stats
        }
    }

    /// The disk cache for the asset root `root`, taken out for an update:
    /// the one in use, or a new one when the root's project is another.
    fn take_cache(&mut self, root: &Path) -> DiskCache {
        let dir = cache_dir(root);
        self.cache
            .take()
            .filter(|c| c.dir() == dir)
            .unwrap_or_else(|| DiskCache::new(dir, cache::LIMIT))
    }
}
