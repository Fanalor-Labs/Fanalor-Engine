//! A model's images into the texture store: when it is installed with a
//! device, or when a device arrives for a model loaded without one.

use std::path::Path;

use fanalor_render::texture::{decode_image_within, Texture, MAX_DECODE_SIDE};

use super::asset::ImageSink;
use super::prepare::{prepare, Refused};
use super::Models;
use crate::error::AssetError;
use crate::handle::Handle;
use crate::path::AssetPath;

impl Models {
    /// Uploads the images of every model loaded without a device — a
    /// headless run's mesh colliders' models — now that `sink` has one.
    /// Only the images: the meshes and materials stay as they were, so
    /// no mesh's [`revision`](crate::Meshes::revision_of) moves and no
    /// collider is rebuilt. Answers how many models took their images.
    ///
    /// Each file is read again rather than its encoded images kept since
    /// its load: a server that never gets a device holds none of them. A
    /// file that is refused now keeps its model as it was, its textures
    /// drawn magenta, and is warned about; its next reload tries again.
    pub fn install_images(&mut self, sink: &mut ImageSink<'_>) -> usize {
        if self.awaiting_images.is_empty() {
            return 0;
        }
        let waiting: Vec<AssetPath> = self.awaiting_images.drain().collect();
        let mut installed = 0;
        for path in waiting {
            let Some(&handle) = self.by_path.get(&path) else {
                continue;
            };
            let images = match prepare(&self.root, &path, &self.limits) {
                Ok(prepared) => prepared.images,
                Err(Refused { reason, .. }) => {
                    log::warn!(
                        "model {}'s images cannot be read: {reason}; its textures draw magenta",
                        path.as_str()
                    );
                    continue;
                }
            };
            let textures = upload(&self.root, images, sink);
            if let Some(asset) = self.store.get_mut(handle) {
                asset.images = textures;
                installed += 1;
            }
        }
        installed
    }
}

/// Decodes and uploads `images` — each embedded one's bytes, or a file
/// beside the model `Textures` loads itself — and answers their handles,
/// in order.
///
/// One image decoded, uploaded and dropped at a time, each held to the
/// device's largest texture: a model's images are never all in memory as
/// pixels at once.
pub(super) fn upload(
    root: &Path,
    images: Vec<(AssetPath, Option<Vec<u8>>)>,
    sink: &mut ImageSink<'_>,
) -> Vec<Handle<Texture>> {
    let max_side = sink
        .device
        .limits()
        .max_texture_dimension_2d
        .min(MAX_DECODE_SIDE);
    images
        .into_iter()
        .map(|(at, encoded)| match encoded {
            Some(bytes) => {
                let decoded =
                    decode_image_within(&bytes, max_side).map_err(|source| AssetError::Decode {
                        path: root.join(at.as_str()),
                        source,
                    });
                drop(bytes);
                sink.textures.provide(sink.device, sink.queue, &at, decoded)
            }
            None => sink.textures.load(sink.device, sink.queue, &at),
        })
        .collect()
}
