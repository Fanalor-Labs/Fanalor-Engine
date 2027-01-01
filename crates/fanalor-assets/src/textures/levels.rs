//! The smaller levels 3D surfaces read of a picture: made with it when it
//! is loaded for one, or later, off the frame, when it was loaded without.
//!
//! What a picture's levels are depends on what reads it
//! ([`TextureUse`]), and a picture loaded for a sprite has none. So a
//! surface says what it reads each picture as, and one that lacks those
//! levels is asked for: read again on a worker — the store keeps no pixels
//! — and its levels added beside the texture under the same handle. The
//! surface draws meanwhile with what there is ([`Texture::view_for`]).

use std::collections::{HashMap, HashSet};

use fanalor_jobs::{JobPool, Task};
use fanalor_render::texture::TextureUse;
use fanalor_render::wgpu::{Device, Queue};
use fanalor_render::Texture;

use super::decode::{read_again, Picture};
use super::preload::Wanted;
use super::{is_render_texture, Textures};
use crate::error::AssetError;
use crate::handle::Handle;
use crate::path::AssetPath;

/// How many pictures are read again at once: each is held whole until it is
/// uploaded.
const AT_ONCE: usize = 4;

/// How many sets of levels a picture keeps before those no surface has
/// asked for lately are let go: a cutoff dragged in the editor asks for one
/// at every step.
const KEPT_SETS: usize = 4;

/// How many [`Textures::update_levels`] ago "lately" is.
const LATELY: u64 = 8;

/// The levels asked for of pictures loaded without them.
#[derive(Debug, Default)]
pub(super) struct LateLevels {
    /// In the order asked; the first few under way.
    asks: Vec<Ask>,
    /// What could not be made: said once, and not tried again until the
    /// picture changes.
    refused: HashSet<(Handle<Texture>, TextureUse)>,
    /// When each set of a picture with several was last asked for, by
    /// [`clock`](Self::clock).
    asked: HashMap<(Handle<Texture>, TextureUse), u64>,
    /// Counts the calls to [`Textures::update_levels`].
    clock: u64,
}

/// One picture to read again.
#[derive(Debug)]
struct Ask {
    path: AssetPath,
    handle: Handle<Texture>,
    /// The pixels it is asked of ([`Textures::revision_of`]): levels of
    /// others are dropped.
    revision: u64,
    uses: Vec<TextureUse>,
    /// Once under way.
    task: Option<Task<Result<Picture, AssetError>>>,
}

impl LateLevels {
    /// `handle` holds other pixels: what is known of the old ones goes.
    pub fn forget(&mut self, handle: Handle<Texture>) {
        self.refused.retain(|(of, _)| *of != handle);
        self.asked.retain(|(of, _), _| *of != handle);
    }

    /// Starts reading as many as may be under way at once.
    fn start(&mut self, root: &std::path::Path, jobs: &JobPool) {
        for ask in self.asks.iter_mut().take(under_way(jobs)) {
            if ask.task.is_none() {
                let (root, path, uses) = (root.to_path_buf(), ask.path.clone(), ask.uses.clone());
                ask.task = Some(jobs.submit(move || read_again(&root, &path, &uses)));
            }
        }
    }
}

/// How many asks may be under way: one where there is no worker, and the
/// work runs where it is polled.
fn under_way(jobs: &JobPool) -> usize {
    if jobs.threads() > 1 {
        AT_ONCE
    } else {
        1
    }
}

impl Textures {
    /// The handle for `path`, as [`load`](Self::load) gives it, its smaller
    /// levels made for each of `uses`: what the 3D surfaces showing it read
    /// it as. A picture loaded before without some of them keeps its handle
    /// and its pixels, and those are asked for:
    /// [`update_levels`](Self::update_levels) makes them off the frame. A
    /// render texture has one level whatever is asked.
    pub fn load_for(
        &mut self,
        device: &Device,
        queue: &Queue,
        path: &AssetPath,
        uses: &[TextureUse],
    ) -> Handle<Texture> {
        if let Some(&handle) = self.by_path.get(path) {
            for &read_as in uses {
                self.ask_levels(path, handle, read_as);
            }
            return handle;
        }
        if is_render_texture(path.as_str()) {
            return self.load_render_texture(device, queue, path);
        }
        let texture = self.read(device, queue, path, uses);
        self.admit(device, queue, path, texture)
    }

    /// [`load_for`](Self::load_for) for many at once, a path named once for
    /// each thing it is read as: those not loaded yet are decoded, and
    /// their levels made, across `jobs`, a few at a time. What a frame does
    /// for the surfaces it is the first to draw.
    pub fn load_all_for(
        &mut self,
        device: &Device,
        queue: &Queue,
        wanted: impl IntoIterator<Item = (AssetPath, TextureUse)>,
        jobs: &JobPool,
    ) {
        let mut files: Vec<Wanted> = Vec::new();
        for (path, read_as) in wanted {
            if !self.needs_decode(&path) {
                self.load_for(device, queue, &path, &[read_as]);
            } else if let Some((_, uses)) = files.iter_mut().find(|(at, _)| *at == path) {
                uses.push(read_as);
            } else {
                files.push((path, vec![read_as]));
            }
        }
        for some in files.chunks(AT_ONCE) {
            self.load_across(device, queue, some, jobs);
        }
    }

    /// Whether `path` is loaded with the levels a surface reading it as
    /// `read_as` samples, or never will have them: a render texture, a file
    /// that would not load. What a frame asks of every picture its surfaces
    /// name, and names the others to [`load_all_for`](Self::load_all_for).
    pub fn is_ready_for(&mut self, path: &AssetPath, read_as: TextureUse) -> bool {
        match self.by_path_handle(path) {
            Some(handle) => self.has_all_for(handle, read_as),
            None => false,
        }
    }

    fn has_all_for(&mut self, handle: Handle<Texture>, read_as: TextureUse) -> bool {
        let texture = self.get(handle);
        if texture.has_levels_for(read_as) {
            if texture.level_uses().len() > 1 {
                self.levels
                    .asked
                    .insert((handle, read_as), self.levels.clock);
            }
            return true;
        }
        self.broken.contains(&handle)
            || self.targets.contains_key(&handle)
            || self.levels.refused.contains(&(handle, read_as))
    }

    /// Asks for `handle`'s levels for `read_as`, unless it has them, or
    /// they are asked for already.
    fn ask_levels(&mut self, path: &AssetPath, handle: Handle<Texture>, read_as: TextureUse) {
        if self.has_all_for(handle, read_as) {
            return;
        }
        let revision = self.revision_of(handle);
        let asks = &mut self.levels.asks;
        let same = |ask: &Ask| ask.handle == handle && ask.revision == revision;
        if asks
            .iter()
            .any(|ask| same(ask) && ask.uses.contains(&read_as))
        {
            return;
        }
        match asks.iter_mut().find(|a| same(a) && a.task.is_none()) {
            Some(ask) => ask.uses.push(read_as),
            None => asks.push(Ask {
                path: path.clone(),
                handle,
                revision,
                uses: vec![read_as],
                task: None,
            }),
        }
    }

    /// Brings in the levels asked for of pictures loaded without them: call
    /// it once a frame while any is
    /// ([`awaits_levels`](Self::awaits_levels)), after what the frame draws
    /// is resolved. They are
    /// read and made on `jobs`, a few pictures at a time, and at most one
    /// picture's are uploaded a call. With no workers — the web — one
    /// picture is read and made a call.
    pub fn update_levels(&mut self, device: &Device, queue: &Queue, jobs: &JobPool) {
        self.levels.clock += 1;
        self.levels.start(&self.root, jobs);
        let done = self
            .levels
            .asks
            .iter_mut()
            .enumerate()
            .find_map(|(at, ask)| Some((at, ask.task.as_mut()?.poll()?)));
        if let Some((at, picture)) = done {
            let ask = self.levels.asks.remove(at);
            self.admit_levels(device, queue, ask, picture);
        }
    }

    /// [`update_levels`](Self::update_levels) until none is asked for,
    /// waiting for each: for a picture that must come out the same whatever
    /// was loaded before it, a screenshot or a thumbnail.
    pub fn finish_levels(&mut self, device: &Device, queue: &Queue, jobs: &JobPool) {
        while !self.levels.asks.is_empty() {
            self.levels.start(&self.root, jobs);
            let mut ask = self.levels.asks.remove(0);
            if let Some(picture) = ask.task.take().and_then(Task::wait) {
                self.admit_levels(device, queue, ask, picture);
            }
        }
    }

    /// Whether levels asked for are not in yet.
    pub fn awaits_levels(&self) -> bool {
        !self.levels.asks.is_empty()
    }

    fn admit_levels(
        &mut self,
        device: &Device,
        queue: &Queue,
        ask: Ask,
        picture: Result<Picture, AssetError>,
    ) {
        let Ask {
            path, handle, uses, ..
        } = ask;
        if self.revision_of(handle) != ask.revision {
            // Other pixels since: what draws them asks again.
            return;
        }
        let label = path.as_str();
        let added = picture.map_err(|e| e.to_string()).and_then(|picture| {
            let texture = self
                .store
                .get_mut(handle)
                .expect("Textures never removes, so every handle it issued resolves");
            picture.levels.iter().try_for_each(|levels| {
                texture
                    .add_levels(device, queue, label, &picture.image, levels)
                    .map_err(|e| e.to_string())
            })
        });
        if let Err(e) = added {
            log::warn!("{label}: {e}; 3D surfaces show it without its smaller levels");
            let refused = uses.iter().map(|&read_as| (handle, read_as));
            self.levels.refused.extend(refused);
            return;
        }
        let now = self.levels.clock;
        let asked = uses.iter().map(|&read_as| ((handle, read_as), now));
        self.levels.asked.extend(asked);
        self.drop_unasked(handle);
    }

    /// Lets go of `handle`'s levels nobody has asked for lately, the oldest
    /// first, while it keeps more than [`KEPT_SETS`].
    fn drop_unasked(&mut self, handle: Handle<Texture>) {
        loop {
            let uses: Vec<TextureUse> = self.get(handle).level_uses().collect();
            if uses.len() <= KEPT_SETS {
                return;
            }
            let last = |read_as: TextureUse| {
                let asked = self.levels.asked.get(&(handle, read_as));
                asked.copied().unwrap_or(0)
            };
            let oldest = uses.into_iter().min_by_key(|&read_as| last(read_as));
            let Some(oldest) = oldest.filter(|&o| last(o) + LATELY < self.levels.clock) else {
                return;
            };
            self.levels.asked.remove(&(handle, oldest));
            if let Some(texture) = self.store.get_mut(handle) {
                texture.drop_levels(oldest);
            }
        }
    }
}
