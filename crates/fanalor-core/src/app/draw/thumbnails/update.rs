//! A frame's thumbnails: the unseen let go, the asked keyed and read from
//! the disk cache, the first not there drawn — what [`Painter`] does
//! outside: drawing, uploading, freeing.

use std::path::PathBuf;

use fanalor_assets::AssetPath;

use super::cache::Kept;
use super::pixels::premultiply_for_ui;
use super::{
    key, walk, AssetThumbnails, Kind, Picture, State, DRAWS_PER_FRAME, HASH_BYTES_PER_FRAME,
    KEEP_FRAMES, READS_PER_FRAME, TRIES,
};
use crate::ui::TextureId;

/// Why a thumbnail was not drawn.
#[derive(Debug)]
pub(in crate::app) enum Unpainted {
    /// Not now, and nothing tried — the asset root's materials not known
    /// yet: tried again next frame, the thumbnails after it drawn
    /// meanwhile.
    NotYet,
    /// Tried and nothing came back — a side world that would not draw, a
    /// read-back that failed: tried again next frame, [`TRIES`] times
    /// before it is given up on as [`Failed`](Self::Failed).
    Retry(String),
    /// Never, as its files stand: said once, its badge shown, tried again
    /// when one of them changes.
    Failed(String),
}

/// What making a thumbnail needs from outside: the asset root, a
/// generator per kind, and the UI.
pub(in crate::app) trait Painter {
    /// The asset root paths are read from.
    fn root(&self) -> PathBuf;

    /// Whether a picture can be shown now — a device to upload it to.
    /// Without one nothing is read from disk or drawn: neither could be
    /// shown.
    fn can_show(&mut self) -> bool;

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
    /// [`KEEP_FRAMES`] frames, then, for those asked for since the last
    /// update in the order asked: keys them — [`HASH_BYTES_PER_FRAME`] of
    /// files read at most past the first — shows those the disk cache
    /// holds ([`READS_PER_FRAME`]), and draws the first it does not
    /// ([`DRAWS_PER_FRAME`]), keeping it on disk.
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
        // Only what is still to be made is cloned: a folder all shown
        // costs a pass over the map and nothing more.
        let mut pending: Vec<(u64, AssetPath)> = self
            .shown
            .iter()
            .filter(|(_, s)| {
                s.asked == now && matches!(s.state, State::Unkeyed | State::Keyed { .. })
            })
            .map(|(path, s)| (s.order, path.clone()))
            .collect();
        if pending.is_empty() {
            return;
        }
        pending.sort_unstable_by_key(|(order, _)| *order);
        let root = painter.root();
        let showable = painter.can_show();
        let mut cache = self.take_cache(&root);
        let (mut hashed, mut reads, mut arrived) = (0, 0, 0);
        for (_, path) in &pending {
            let Some(shown) = self.shown.get_mut(path) else {
                continue;
            };
            if shown.state == State::Unkeyed {
                if hashed >= HASH_BYTES_PER_FRAME {
                    continue;
                }
                let files = walk::files_of(&root, path, shown.kind);
                let (key, read) = key::key(&root, path, &files, &mut self.sums);
                hashed += read;
                shown.state = State::Keyed {
                    files,
                    key,
                    read: false,
                };
            }
            // Read only what can be shown: without a device the read
            // would be wasted, and its picture drawn again after.
            let State::Keyed {
                files,
                key,
                read: read @ false,
            } = &mut shown.state
            else {
                continue;
            };
            if !showable || (!shown.redraw && reads >= READS_PER_FRAME) {
                continue;
            }
            *read = true;
            if shown.redraw {
                continue;
            }
            reads += 1;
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
        for (_, path) in pending.iter().filter(|_| showable) {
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
            let failed = |shown: &mut super::Shown, why: &str| {
                log::warn!(
                    "the thumbnail of {} is not drawn: {why}; its badge is shown",
                    path.as_str()
                );
                shown.state = State::Failed {
                    files: files.clone(),
                };
            };
            match painter.draw(path, shown.kind) {
                Ok(rgba) => {
                    drawn += 1;
                    cache.write(key, &rgba);
                    if replace(shown, painter, rgba) {
                        shown.state = State::Done {
                            files: files.clone(),
                            key,
                        };
                        shown.redraw = false;
                        shown.tries = 0;
                        self.stats.drawn += 1;
                        arrived += 1;
                    }
                }
                // Nothing tried: the next one may draw.
                Err(Unpainted::NotYet) => {}
                Err(Unpainted::Retry(why)) => {
                    drawn += 1;
                    shown.tries += 1;
                    if shown.tries >= TRIES {
                        failed(shown, &format!("{why}, {TRIES} times"));
                    }
                }
                Err(Unpainted::Failed(why)) => {
                    drawn += 1;
                    failed(shown, &why);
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
