//! The levels asked for of pictures loaded without them, and when each is
//! made: at once, or for a mask's cutoff another can stand in for, once it
//! has stopped moving.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use fanalor_gltf::Limits;
use fanalor_jobs::{JobPool, Task};
use fanalor_render::texture::TextureUse;
use fanalor_render::Texture;

use super::super::decode::{read_again, Picture};
use super::AT_ONCE;
use crate::error::AssetError;
use crate::handle::Handle;
use crate::path::AssetPath;

/// How many updates running a cutoff is asked for before it is taken to
/// have stopped: half a second of frames. A set is a whole picture read,
/// averaged and uploaded; the nearest cutoff's is off by a few leaves far
/// away.
pub(in crate::textures) const STILL_FOR: u32 = 30;

/// What is asked for, and what is known of what was.
#[derive(Debug, Default)]
pub(in crate::textures) struct LateLevels {
    /// In the order asked.
    pub(super) asks: Vec<Ask>,
    /// Pictures that could not be read again: said once, and not tried
    /// again until they change.
    pub(super) refused: HashSet<Handle<Texture>>,
    /// When each set of a picture with several was last asked for, by
    /// [`clock`](Self::clock).
    pub(super) asked: HashMap<(Handle<Texture>, TextureUse), u64>,
    /// Counts the updates, and the waits for a picture to keep.
    pub(super) clock: u64,
}

/// One picture to read again.
#[derive(Debug)]
pub(super) struct Ask {
    pub path: AssetPath,
    pub handle: Handle<Texture>,
    /// The pixels it is asked of
    /// ([`Textures::revision_of`](crate::Textures::revision_of)): levels of
    /// others are dropped.
    pub revision: u64,
    pub uses: Vec<TextureUse>,
    /// The caps its model is read under, for an image inside one.
    limits: Limits,
    /// For a cutoff another set stands in for, how many updates running it
    /// has been asked for; `None` for what is made as soon as it can be.
    still: Option<u32>,
    /// Whether it was asked for since the last update.
    asked: bool,
    /// Once under way.
    task: Option<Task<Result<Picture, AssetError>>>,
}

impl Ask {
    /// One of `handle`'s pixels at `revision`, for no use yet.
    pub fn of(path: &AssetPath, handle: Handle<Texture>, revision: u64, limits: Limits) -> Self {
        Self {
            path: path.clone(),
            handle,
            revision,
            uses: Vec::new(),
            limits,
            still: None,
            asked: true,
            task: None,
        }
    }

    /// Starts reading it on `jobs`, unless it is being read.
    pub fn start(&mut self, root: &Path, jobs: &JobPool) {
        if self.task.is_none() {
            let (root, path) = (root.to_path_buf(), self.path.clone());
            let (uses, limits) = (self.uses.clone(), self.limits);
            self.task = Some(jobs.submit(move || read_again(&root, &path, &uses, &limits)));
        }
    }

    /// What it read, once it has; `None` for one not started.
    pub fn wait(&mut self) -> Option<Result<Picture, AssetError>> {
        self.task.take().and_then(Task::wait)
    }

    fn same_pixels(&self, other: &Self) -> bool {
        self.handle == other.handle && self.revision == other.revision
    }
}

impl LateLevels {
    /// `handle` holds other pixels: what is known of the old ones goes.
    pub fn forget(&mut self, handle: Handle<Texture>) {
        self.refused.remove(&handle);
        self.asked.retain(|(of, _), _| *of != handle);
    }

    /// Asks for the levels `read_as` reads of what `of` names; `stand_in`
    /// says that it has another colour's. Asked for already, it is only
    /// still wanted.
    pub(super) fn ask(&mut self, of: Ask, read_as: TextureUse, stand_in: bool) {
        let mut colour_coming = false;
        for ask in self.asks.iter_mut().filter(|ask| ask.same_pixels(&of)) {
            if ask.uses.contains(&read_as) {
                ask.asked = true;
                return;
            }
            colour_coming |= ask.still.is_none() && ask.uses.iter().any(|u| u.is_color());
        }
        let cutoff = matches!(read_as, TextureUse::CutOut { .. });
        if cutoff && (stand_in || colour_coming) {
            self.asks.push(Ask {
                uses: vec![read_as],
                still: Some(0),
                ..of
            });
            return;
        }
        let waiting = self
            .asks
            .iter_mut()
            .find(|ask| ask.same_pixels(&of) && ask.task.is_none() && ask.still.is_none());
        match waiting {
            Some(ask) => ask.uses.push(read_as),
            None => self.asks.push(Ask {
                uses: vec![read_as],
                ..of
            }),
        }
    }

    /// An update: counts one more for each cutoff asked for since the last,
    /// and lets go of one that was not — it moved on.
    pub(super) fn hold(&mut self) {
        self.asks.retain_mut(|ask| {
            let asked = std::mem::take(&mut ask.asked);
            match &mut ask.still {
                Some(still) if ask.task.is_none() => {
                    *still += 1;
                    asked
                }
                _ => true,
            }
        });
    }

    /// The next to start, while fewer are under way than may be: one where
    /// there is no worker, and the work runs where it is polled. A cutoff
    /// waits until it has stopped, its picture `has_room` for its set and
    /// none of it is being read.
    pub(super) fn next(
        &self,
        jobs: &JobPool,
        has_room: impl Fn(Handle<Texture>) -> bool,
    ) -> Option<usize> {
        let at_once = if jobs.threads() > 1 { AT_ONCE } else { 1 };
        let under_way = || self.asks.iter().filter(|ask| ask.task.is_some());
        if under_way().count() >= at_once {
            return None;
        }
        self.asks.iter().position(|ask| {
            ask.task.is_none()
                && ask.still.is_none_or(|still| {
                    still >= STILL_FOR
                        && has_room(ask.handle)
                        && !under_way().any(|other| other.handle == ask.handle)
                })
        })
    }

    /// One that has been read, and what was: with no worker, the one under
    /// way is read here.
    pub(super) fn take_done(&mut self) -> Option<(Ask, Result<Picture, AssetError>)> {
        let (at, picture) = self
            .asks
            .iter_mut()
            .enumerate()
            .find_map(|(at, ask)| Some((at, ask.task.as_mut()?.poll()?)))?;
        Some((self.asks.remove(at), picture))
    }

    /// Takes out every ask that `wanted` names.
    pub(super) fn take_for(&mut self, wanted: &[(AssetPath, TextureUse)]) -> Vec<Ask> {
        let named = |ask: &mut Ask| {
            let mut wanted = wanted.iter();
            wanted.any(|(path, read_as)| *path == ask.path && ask.uses.contains(read_as))
        };
        self.asks.extract_if(.., named).collect()
    }
}
