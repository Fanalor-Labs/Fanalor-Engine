//! A load's textures: decodes asked for on the pool, and uploaded as they
//! arrive.

use fanalor_assets::{AssetPath, TextureLayers};
use fanalor_jobs::JobPool;
use fanalor_render::texture::TextureUse;

use super::super::decodes::Decodes;
use crate::app::App;

impl App {
    /// The textures of `images` this load must wait for, each decode started
    /// — with the smaller levels its surfaces read — unless another load
    /// already has. None without a texture store (a
    /// run with no window has nothing to upload to).
    pub(super) fn request_decodes(
        &self,
        images: Vec<(AssetPath, Vec<TextureUse>)>,
        decodes: &mut Decodes,
        jobs: &JobPool,
    ) -> Vec<AssetPath> {
        let Some(textures) = self.textures.as_ref() else {
            return Vec::new();
        };
        images
            .into_iter()
            .filter_map(|(path, uses)| {
                let wanted = decodes.is_pending(&path) || textures.needs_decode(&path);
                wanted.then(|| {
                    decodes.request(jobs, textures.root(), &path, &uses);
                    path
                })
            })
            .collect()
    }

    /// Starts making the textures with `layers` there are none of; answers
    /// them. None without a texture store.
    pub(super) fn request_layers(&mut self, layers: Vec<TextureLayers>) -> Vec<TextureLayers> {
        let Some(textures) = self.textures.as_mut() else {
            return Vec::new();
        };
        for of in &layers {
            textures.load_ahead(of.clone());
        }
        layers
    }

    /// Goes on making the texture with the layers `of`: `None` once it is
    /// there, or the device it was for is not; otherwise whether one came in.
    pub(super) fn continue_layers(&mut self, of: &TextureLayers, jobs: &JobPool) -> Option<bool> {
        let textures = self.textures.as_mut()?;
        let context = self.renderer.as_ref()?.context();
        textures.continue_ahead(context.device(), context.queue(), of, jobs)
    }

    /// Uploads pixels decoded on the pool, if there is still a device.
    pub(super) fn admit_decoded(&mut self, decoded: fanalor_assets::DecodedTexture) {
        let (Some(textures), Some(renderer)) = (self.textures.as_mut(), self.renderer.as_ref())
        else {
            return;
        };
        let context = renderer.context();
        textures.admit_decoded(context.device(), context.queue(), decoded);
    }
}
