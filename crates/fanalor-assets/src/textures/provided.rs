//! Pixels that do not come from their path's own file: an image inside a
//! model, cached under its sub-asset path.

use fanalor_gltf::Limits;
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
    ///
    /// It has no smaller levels but those the path had: for pixels a 3D
    /// surface shows, [`provide_for`](Self::provide_for).
    pub fn provide(
        &mut self,
        device: &Device,
        queue: &Queue,
        path: &AssetPath,
        image: Result<DecodedImage, AssetError>,
    ) -> Handle<Texture> {
        self.provide_for(device, queue, path, image, &[])
    }

    /// [`provide`](Self::provide), the smaller levels made for each of
    /// `uses`, and for those it had: what the 3D surfaces showing it read
    /// it as. This is when to say it of pixels no file holds: a surface
    /// asking later would have them read again, and there is nothing to
    /// read.
    pub fn provide_for(
        &mut self,
        device: &Device,
        queue: &Queue,
        path: &AssetPath,
        image: Result<DecodedImage, AssetError>,
        uses: &[TextureUse],
    ) -> Handle<Texture> {
        let mut all = self.level_uses(path);
        all.extend(uses);
        let picture = image.map(|image| Picture::of(image, &all));
        self.provide_picture(device, queue, path, picture, &Limits::DEFAULT)
    }

    /// The uses `path`'s texture holds levels for: none for one not
    /// loaded.
    pub(crate) fn level_uses(&self, path: &AssetPath) -> Vec<TextureUse> {
        self.by_path_handle(path)
            .map(|handle| self.get(handle).level_uses().collect())
            .unwrap_or_default()
    }

    /// [`provide`](Self::provide), the levels its model's materials read
    /// made with it, the model read under `limits`.
    pub(crate) fn provide_picture(
        &mut self,
        device: &Device,
        queue: &Queue,
        path: &AssetPath,
        picture: Result<Picture, AssetError>,
        limits: &Limits,
    ) -> Handle<Texture> {
        let texture: Result<Texture, AssetError> =
            picture.and_then(|picture| self.upload(device, queue, path, &picture));
        let Some(&handle) = self.by_path.get(path) else {
            let handle = self.admit(device, queue, path, texture);
            self.provided.insert(handle, *limits);
            return handle;
        };
        if let Some(known) = self.provided.get_mut(&handle) {
            *known = *limits;
        }
        match texture {
            Ok(texture) => self.swap(device, handle, texture),
            Err(e) => log::warn!("{e}; keeping the previously loaded texture"),
        }
        handle
    }
}
