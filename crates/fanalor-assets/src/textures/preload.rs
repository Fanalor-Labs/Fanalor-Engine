//! Many textures loaded at once: decoded across the job pool, uploaded in
//! order on the caller.

use std::collections::HashSet;
use std::path::Path;

use fanalor_jobs::JobPool;
use fanalor_render::texture::TextureUse;
use fanalor_render::wgpu::{Device, Queue};
use fanalor_render::Texture;

use super::{decode_picture, Picture, Textures};
use crate::error::AssetError;
use crate::handle::Handle;
use crate::path::AssetPath;

impl Textures {
    /// Loads every path in `paths` not loaded yet, as [`Textures::load`]
    /// would one by one, and returns how many it loaded. A render texture
    /// is made, not read: it is left to [`Textures::load`].
    ///
    /// Reading and decoding a PNG — the inflate — is most of a texture's
    /// load and needs no device, so those run across `jobs`; the uploads
    /// stay on the caller, in `paths`' order, so handles come out the same
    /// as loading them in a loop. A path that fails gets its private
    /// placeholder, exactly as `load` gives it. What a scene opens with is
    /// the case: dozens of sheets, each decoded on its own core.
    pub fn preload(
        &mut self,
        device: &Device,
        queue: &Queue,
        paths: impl IntoIterator<Item = AssetPath>,
        jobs: &JobPool,
    ) -> usize {
        let mut seen = HashSet::new();
        let wanted: Vec<Wanted> = paths
            .into_iter()
            .filter(|path| self.needs_decode(path) && seen.insert(path.clone()))
            .map(|path| (path, Vec::new()))
            .collect();
        self.load_across(device, queue, &wanted, jobs);
        wanted.len()
    }

    /// Reads and decodes `wanted` across `jobs`, each with the levels its
    /// uses read, and uploads and admits them in order. Each is a file not
    /// loaded yet, named once.
    pub(super) fn load_across(
        &mut self,
        device: &Device,
        queue: &Queue,
        wanted: &[Wanted],
        jobs: &JobPool,
    ) {
        type Slot<'a> = (&'a Wanted, Option<Result<Picture, AssetError>>);
        let mut decoded: Vec<Slot<'_>> = wanted.iter().map(|w| (w, None)).collect();
        let root = self.root_path().to_path_buf();
        jobs.for_each_chunk_mut(&mut decoded, 1, |_, chunk| {
            for ((path, uses), slot) in chunk {
                *slot = Some(decode_picture(&root, path, uses));
            }
        });
        for ((path, _), picture) in decoded {
            let texture = picture
                .expect("every slot is decoded before the scope returns")
                .and_then(|picture| self.upload(device, queue, path, &picture));
            self.admit(device, queue, path, texture);
        }
    }

    /// Whether loading `path` would read and decode a file: it is not
    /// loaded yet and is not a render texture (which is made, not read).
    /// What a loader asks before handing the decode to a thread.
    pub fn needs_decode(&self, path: &AssetPath) -> bool {
        !self.is_loaded(path) && !super::is_render_texture(path.as_str())
    }

    /// Uploads what [`DecodedTexture::decode`] made elsewhere and caches it
    /// under its path, as [`Textures::load`] would have — a failed decode
    /// gets its private placeholder. A path loaded in the meantime keeps
    /// what it has and the pixels are dropped.
    pub fn admit_decoded(
        &mut self,
        device: &Device,
        queue: &Queue,
        decoded: DecodedTexture,
    ) -> Handle<Texture> {
        if let Some(handle) = self.by_path_handle(&decoded.path) {
            return handle;
        }
        let texture = decoded
            .picture
            .and_then(|picture| self.upload(device, queue, &decoded.path, &picture));
        self.admit(device, queue, &decoded.path, texture)
    }
}

/// A picture to load, and what surfaces read it as.
pub(super) type Wanted = (AssetPath, Vec<TextureUse>);

/// A texture's pixels, read and inflated with no device — on any thread —
/// waiting for [`Textures::admit_decoded`] to upload them. How a load that
/// spans frames keeps the decode off the frame.
#[derive(Debug)]
pub struct DecodedTexture {
    path: AssetPath,
    picture: Result<Picture, AssetError>,
}

impl DecodedTexture {
    /// Reads and decodes `path` under `root` — the store's
    /// [`root`](Textures::root) — or keeps why it would not.
    pub fn decode(root: &Path, path: AssetPath) -> Self {
        Self::decode_for(root, path, &[])
    }

    /// [`decode`](Self::decode), and the smaller levels each of `uses`
    /// reads, which a 3D surface samples: made here, off the frame, rather
    /// than where it is uploaded.
    pub fn decode_for(root: &Path, path: AssetPath, uses: &[TextureUse]) -> Self {
        let picture = decode_picture(root, &path, uses);
        Self { path, picture }
    }

    /// The path it was read from.
    pub fn path(&self) -> &AssetPath {
        &self.path
    }
}
