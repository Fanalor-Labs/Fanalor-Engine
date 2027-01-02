//! The smaller levels 3D surfaces read of a picture: made with it when it
//! is loaded for one, or later, off the frame, when it was loaded without.
//!
//! What a picture's levels are depends on what reads it
//! ([`TextureUse`]), and a picture loaded for a sprite has none. So a
//! surface says what it reads each picture as, and one that lacks those
//! levels is asked for (`levels/asks.rs`): read again on a worker — the
//! store keeps no pixels — and its levels added under the same handle. The
//! surface draws meanwhile with what there is ([`Texture::view_for`]).

mod asks;

use fanalor_gltf::Limits;
use fanalor_jobs::JobPool;
use fanalor_render::texture::TextureUse;
use fanalor_render::wgpu::{Device, Queue};
use fanalor_render::Texture;

use super::decode::Picture;
use super::preload::Wanted;
use super::{is_render_texture, Textures};
use crate::error::AssetError;
use crate::handle::Handle;
use crate::path::AssetPath;
use asks::Ask;
pub(super) use asks::{LateLevels, STILL_FOR};

/// How many pictures are read at once: each is held whole until it is
/// uploaded.
pub(super) const AT_ONCE: usize = 4;

/// How many sets of levels a picture keeps before those no surface has
/// asked for lately are let go, and as many cutoffs of one picture as are
/// given sets of their own while all are in use: the nearest serves the
/// others.
const KEPT_SETS: usize = 4;

/// How many [`Textures::update_levels`] ago "lately" is.
const LATELY: u64 = 8;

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
            || self.levels.refused.contains(&handle)
    }

    /// Asks for `handle`'s levels for `read_as`, unless it has them.
    fn ask_levels(&mut self, path: &AssetPath, handle: Handle<Texture>, read_as: TextureUse) {
        if self.has_all_for(handle, read_as) {
            return;
        }
        let of = Ask::of(
            path,
            handle,
            self.revision_of(handle),
            self.limits_of(handle),
        );
        let stand_in = self.get(handle).level_uses().any(TextureUse::is_color);
        self.levels.ask(of, read_as, stand_in);
    }

    /// The caps `handle`'s model was read under, for an image inside one.
    pub(super) fn limits_of(&self, handle: Handle<Texture>) -> Limits {
        let provided = self.provided.get(&handle).copied();
        provided.unwrap_or(Limits::DEFAULT)
    }

    /// Brings in the levels asked for of pictures loaded without them: call
    /// it once a frame while any is
    /// ([`awaits_levels`](Self::awaits_levels)), after what the frame draws
    /// is resolved. They are read and made on `jobs`, a few pictures at a
    /// time, and at most one picture's are uploaded a call. With no workers
    /// — the web — one picture is read and made a call.
    ///
    /// A mask's cutoff another set can stand in for is made its own only
    /// once it has been asked for through half a second of calls: one in
    /// motion — a dissolve — reads nothing and draws through the nearest.
    ///
    /// The textures with layers asked for are made here too, a layer at most
    /// a call ([`load_layers`](Self::load_layers)).
    pub fn update_levels(&mut self, device: &Device, queue: &Queue, jobs: &JobPool) {
        self.levels.clock += 1;
        self.levels.hold();
        while let Some(at) = self.levels.next(jobs, |handle| self.has_room(handle)) {
            self.levels.asks[at].start(&self.root, jobs);
        }
        if let Some((ask, picture)) = self.levels.take_done() {
            self.admit_levels(device, queue, ask, picture);
        }
        self.update_layers(device, queue, jobs);
    }

    /// Makes the levels of `wanted` that are missing now, waiting for them
    /// and for nothing else asked for: for a picture that must come out the
    /// same whatever was loaded before it, a screenshot or a thumbnail. A
    /// path not loaded is left alone.
    pub fn finish_levels(
        &mut self,
        device: &Device,
        queue: &Queue,
        wanted: &[(AssetPath, TextureUse)],
        jobs: &JobPool,
    ) {
        self.levels.clock += 1;
        for (path, read_as) in wanted {
            if let Some(handle) = self.by_path_handle(path) {
                self.ask_levels(path, handle, *read_as);
            }
        }
        let mut asks = self.levels.take_for(wanted);
        while !asks.is_empty() {
            let mut some: Vec<Ask> = asks.drain(..asks.len().min(AT_ONCE)).collect();
            for ask in &mut some {
                ask.start(&self.root, jobs);
            }
            for mut ask in some {
                if let Some(picture) = ask.wait() {
                    self.admit_levels(device, queue, ask, picture);
                }
            }
        }
    }

    /// Whether levels asked for are not in yet, or a texture with layers is
    /// not: under way, in line, or a cutoff's that has not held still.
    pub fn awaits_levels(&self) -> bool {
        !self.levels.asks.is_empty() || self.awaits_layers()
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
        let added = picture
            .map_err(|e| e.to_string())
            .and_then(|picture| self.add_levels(device, queue, (&path, handle), &picture));
        if let Err(e) = added {
            log::warn!(
                "{}: {e}; 3D surfaces show it without its smaller levels",
                path.as_str()
            );
            self.levels.refused.insert(handle);
            return;
        }
        let now = self.levels.clock;
        let asked = uses.iter().map(|&read_as| ((handle, read_as), now));
        self.levels.asked.extend(asked);
        self.drop_unasked(handle);
    }

    /// Puts `picture`'s levels under `handle`, which holds its pixels. One
    /// that has none yet is made again with them inside, a third more
    /// memory, and the one it had goes once nothing bound to it is left;
    /// one that has some takes a texture beside it for each.
    fn add_levels(
        &mut self,
        device: &Device,
        queue: &Queue,
        (path, handle): (&AssetPath, Handle<Texture>),
        picture: &Picture,
    ) -> Result<(), String> {
        let texture = self.get(handle);
        let size = (texture.width(), texture.height());
        // One of another size is another picture: refused below.
        let same = size == (picture.image.width, picture.image.height);
        if same && texture.level_uses().len() == 0 {
            let whole = self.upload(device, queue, path, picture);
            self.put(device, handle, whole.map_err(|e| e.to_string())?);
            return Ok(());
        }
        let texture = self
            .store
            .get_mut(handle)
            .expect("Textures never removes, so every handle it issued resolves");
        picture.levels.iter().try_for_each(|levels| {
            texture
                .add_levels(device, queue, path.as_str(), &picture.image, levels)
                .map_err(|e| e.to_string())
        })
    }

    /// Whether another cutoff's set may be made for `handle`: it keeps few
    /// enough, or one that would go.
    fn has_room(&self, handle: Handle<Texture>) -> bool {
        self.get(handle).level_uses().len() < KEPT_SETS || self.unasked(handle).is_some()
    }

    /// The set of `handle`'s nobody has asked for the longest, where that
    /// is not lately.
    fn unasked(&self, handle: Handle<Texture>) -> Option<TextureUse> {
        let last = |read_as: TextureUse| {
            let asked = self.levels.asked.get(&(handle, read_as));
            asked.copied().unwrap_or(0)
        };
        let uses = self.get(handle).level_uses();
        uses.min_by_key(|&read_as| last(read_as))
            .filter(|&oldest| last(oldest) + LATELY < self.levels.clock)
    }

    /// Lets go of `handle`'s levels nobody has asked for lately, the oldest
    /// first, while it keeps more than [`KEPT_SETS`].
    fn drop_unasked(&mut self, handle: Handle<Texture>) {
        while self.get(handle).level_uses().len() > KEPT_SETS {
            let Some(oldest) = self.unasked(handle) else {
                return;
            };
            self.levels.asked.remove(&(handle, oldest));
            if let Some(texture) = self.store.get_mut(handle) {
                texture.drop_levels(oldest);
            }
        }
    }
}
