//! A load's textures: decodes asked for on the pool, and uploaded as they
//! arrive.

use fanalor_assets::AssetPath;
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
