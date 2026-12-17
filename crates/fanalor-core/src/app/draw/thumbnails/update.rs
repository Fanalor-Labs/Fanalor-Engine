//! A frame's thumbnails: the unseen let go, the asked keyed and read from
//! the disk cache, the first not there drawn — what [`Painter`] does
//! outside: drawing, uploading, freeing.

use std::path::PathBuf;

use fanalor_assets::AssetPath;

use super::cache::Kept;
use super::pixels::premultiply_for_ui;
use super::{
    key, walk, AssetThumbnails, Kind, Picture, State, DRAWS_PER_FRAME, HASH_BYTES_PER_FRAME,
    KEEP_FRAMES,
};
use crate::ui::TextureId;

/// How many thumbnails were made, and when: what a tool reads to see the
/// cache at work (the editor bridge's `thumbnails`), and a test.
///
/// Non-exhaustive, so a count can be added in a 0.6.x patch; read only,
/// made by the engine, never by a struct literal outside it:
///
/// ```compile_fail
/// let stats = fanalor_core::ThumbnailStats {
///     frames: 0,
///     drawn: 0,
///     read: 0,
///     most_drawn_in_a_frame: 0,
///     shown: 0,
///     first_asked: None,
///     last_shown: None,
/// };
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct ThumbnailStats {
    /// Frames the thumbnails were updated in.
    pub frames: u64,
    /// Pictures drawn by their generator, in all.
    pub drawn: u64,
    /// Pictures read from the disk cache, in all.
    pub read: u64,
    /// The most drawn in one frame.
    pub most_drawn_in_a_frame: u64,
    /// Thumbnails with a picture now.
    pub shown: usize,
    /// The frame (counting from 0) a thumbnail was first asked for in.
    pub first_asked: Option<u64>,
    /// The last frame a picture arrived in, drawn or read.
    pub last_shown: Option<u64>,
}

/// Why a thumbnail was not drawn.
#[derive(Debug)]
pub(in crate::app) enum Unpainted {
    /// Not now — no device yet, or the asset root's materials not known:
    /// tried again next frame.
    NotYet,
    /// Never, as its files stand: said once, its badge shown, tried again
    /// when one of them changes.
    Failed(String),
}

/// What making a thumbnail needs from outside: the asset root, a
/// generator per kind, and the UI.
pub(in crate::app) trait Painter {
    /// The asset root paths are read from.
    fn root(&self) -> PathBuf;

    /// The picture of `path`, drawn as `kind` is: [`SIZE`](super::SIZE) a
    /// side, sRGB, alpha straight.
    fn draw(&mut self, path: &AssetPath, kind: Kind) -> Result<Vec<u8>, Unpainted>;

    /// `rgba` (alpha premultiplied for the UI) uploaded and handed to the
    /// UI; `None` with no device.
    fn show(&mut self, rgba: &[u8]) -> Option<Picture>;

    /// Lets go of a UI id [`show`](Self::show) gave.
    fn free(&mut self, id: TextureId);
}

impl AssetThumbnails {
    /// Lets go of the thumbnails asked for in none of the last
    /// [`KEEP_FRAMES`] frames, then keys the ones asked for since the last
    /// update — [`HASH_BYTES_PER_FRAME`] of files at most past the first —
    /// shows every one the disk cache holds, and draws the first that it
    /// does not ([`DRAWS_PER_FRAME`]), keeping it on disk.
    pub(in crate::app) fn update(&mut self, painter: &mut dyn Painter) {
        let now = self.frame;
        self.frame += 1;
        self.stats.frames = self.frame;
        self.shown.retain(|_, shown| {
            let kept = shown.asked + KEEP_FRAMES >= now;
            if !kept {
                if let Some(picture) = shown.picture.take() {
                    painter.free(picture.id);
                }
            }
            kept
        });
        let requests = std::mem::take(&mut self.requests);
        if requests.is_empty() {
            return;
        }
        let root = painter.root();
        let mut cache = self.take_cache(&root);
        let mut hashed = 0;
        let mut arrived = 0;
        for path in &requests {
            let Some(shown) = self.shown.get_mut(path) else {
                continue;
            };
            if shown.state == State::Unkeyed {
                if hashed >= HASH_BYTES_PER_FRAME {
                    continue;
                }
                let files = walk::walk(&root, path);
                let (key, read) = key::key(&root, path, &files);
                hashed += read.max(1);
                shown.state = State::Keyed {
                    files,
                    key,
                    read: false,
                };
            }
            let State::Keyed { files, key, read } = &mut shown.state else {
                continue;
            };
            if std::mem::replace(read, true) {
                continue;
            }
            let (files, key) = (files.clone(), *key);
            if let Kept::Picture(rgba) = cache.read(key) {
                if replace(shown, painter, rgba) {
                    shown.state = State::Done { files, key };
                    self.stats.read += 1;
                    arrived += 1;
                }
            }
        }

        let mut drawn = 0;
        for path in &requests {
            if drawn == DRAWS_PER_FRAME {
                break;
            }
            let Some(shown) = self.shown.get_mut(path) else {
                continue;
            };
            let State::Keyed {
                files,
                key,
                read: true,
            } = &shown.state
            else {
                continue;
            };
            let (files, key) = (files.clone(), *key);
            match painter.draw(path, shown.kind) {
                Ok(rgba) => {
                    drawn += 1;
                    cache.write(key, &rgba);
                    if replace(shown, painter, rgba) {
                        shown.state = State::Done { files, key };
                        self.stats.drawn += 1;
                        arrived += 1;
                    }
                }
                Err(Unpainted::NotYet) => break,
                Err(Unpainted::Failed(why)) => {
                    drawn += 1;
                    log::warn!(
                        "the thumbnail of {} is not drawn: {why}; its badge is shown",
                        path.as_str()
                    );
                    shown.state = State::Done { files, key };
                }
            }
        }
        self.cache = Some(cache);
        self.stats.most_drawn_in_a_frame = self.stats.most_drawn_in_a_frame.max(drawn);
        if arrived > 0 {
            self.stats.last_shown = Some(now);
        }
    }
}

/// Shows `rgba` (straight) as `shown`'s picture, letting go of the one
/// before; whether it is shown — not without a device.
fn replace(shown: &mut super::Shown, painter: &mut dyn Painter, mut rgba: Vec<u8>) -> bool {
    premultiply_for_ui(&mut rgba);
    let Some(picture) = painter.show(&rgba) else {
        return false;
    };
    if let Some(old) = shown.picture.replace(picture) {
        painter.free(old.id);
    }
    true
}
