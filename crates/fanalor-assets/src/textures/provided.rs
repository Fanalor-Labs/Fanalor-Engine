//! Pixels that do not come from their path's own file: an image inside a
//! model, cached under its sub-asset path.

use fanalor_render::texture::{DecodedImage, TextureUse};
use fanalor_render::wgpu::{Device, Queue};
use fanalor_render::Texture;

use super::{Picture, Textures};
use crate::error::AssetError;
use crate::handle::Handle;
use crate::path::AssetPath;

impl Textures {
    /// Caches `image` under `path` — an image a model holds, named by its
    /// sub-asset path (`models/crate.glb#Image0`) — and returns its handle,
    /// as [`load`](Self::load) would for a file: once per path, a
    /// failure drawn as the checker under a handle of its own.
    ///
    /// A path already cached keeps its handle and takes the new pixels
    /// (a model's re-import), or, when they fail, keeps the old ones and
    /// warns — the rule [`reload`](Self::reload) follows.
    pub fn provide(
        &mut self,
        device: &Device,
        queue: &Queue,
        path: &AssetPath,
        image: Result<DecodedImage, AssetError>,
    ) -> Handle<Texture> {
        let uses = self.level_uses(path);
        let picture = image.map(|image| Picture::of(image, &uses));
        self.provide_picture(device, queue, path, picture)
    }

    /// The uses `path`'s texture holds levels for: none for one not
    /// loaded.
    pub(crate) fn level_uses(&self, path: &AssetPath) -> Vec<TextureUse> {
        self.by_path_handle(path)
            .map(|handle| self.get(handle).level_uses().collect())
            .unwrap_or_default()
    }

    /// [`provide`](Self::provide), the levels its model's materials read
    /// made with it.
    pub(crate) fn provide_picture(
        &mut self,
        device: &Device,
        queue: &Queue,
        path: &AssetPath,
        picture: Result<Picture, AssetError>,
    ) -> Handle<Texture> {
        let texture: Result<Texture, AssetError> =
            picture.and_then(|picture| self.upload(device, queue, path, &picture));
        let Some(&handle) = self.by_path.get(path) else {
            let handle = self.admit(device, queue, path, texture);
            self.provided.insert(handle);
            return handle;
        };
        match texture {
            Ok(texture) => self.swap(device, handle, texture),
            Err(e) => log::warn!("{e}; keeping the previously loaded texture"),
        }
        handle
    }
}
