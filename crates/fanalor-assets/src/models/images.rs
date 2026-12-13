//! A model's images into the texture store: when it is installed with a
//! device, when a device arrives for a model loaded without one, or when
//! the device they were on is made again.

use std::path::Path;

use fanalor_render::texture::{decode_image_within, Texture, MAX_DECODE_SIDE};

use super::asset::ImageSink;
use super::prepare::{prepare, Refused};
use super::{ModelSinks, Models};
use crate::error::AssetError;
use crate::handle::Handle;
use crate::path::AssetPath;

impl Models {
    /// The device every model's images were on was lost and another made
    /// (decision d158): each loaded model with images waits for
    /// [`install_images`](Self::install_images) again, as a model loaded
    /// without a device waits. Its meshes and materials stay, so no mesh's
    /// [`revision`](crate::Meshes::revision_of) moves and no collider is
    /// rebuilt; its images keep their handles. Answers how many wait.
    pub fn images_lost(&mut self) -> usize {
        for (path, &handle) in &self.by_path {
            let Some(asset) = self.store.get(handle) else {
                continue;
            };
            if !asset.images.is_empty() {
                self.awaiting_images
                    .entry(path.clone())
                    .or_insert(asset.images.len());
            }
        }
        self.awaiting_images.len()
    }

    /// Uploads the images of every model loaded without a device — a
    /// headless run's mesh colliders' models — now that `sinks` has one
    /// (with no [`ModelSinks::images`] it does nothing). Only the images:
    /// the meshes and materials stay as they were, so no mesh's
    /// [`revision`](crate::Meshes::revision_of) moves and no collider is
    /// rebuilt. Answers how many models took their images.
    ///
    /// Each file is read again rather than its encoded images kept since
    /// its load: a server that never gets a device holds none of them. A
    /// file whose image count changed since its load was edited while it
    /// waited, so its materials no longer match its images: it is
    /// installed whole, its meshes included, as a reload would. A file
    /// that is refused now keeps its model as it was, its textures drawn
    /// magenta, and is warned about; it waits for its file's next edit.
    pub fn install_images(&mut self, sinks: &mut ModelSinks<'_>) -> usize {
        if sinks.images.is_none() || self.awaiting_images.is_empty() {
            return 0;
        }
        let waiting: Vec<(AssetPath, usize)> = self.awaiting_images.drain().collect();
        let mut installed = 0;
        for (path, expected) in waiting {
            let Some(&handle) = self.by_path.get(&path) else {
                continue;
            };
            let prepared = match prepare(&self.root, &path, &self.limits) {
                Ok(prepared) => prepared,
                Err(Refused { reason, .. }) => {
                    log::warn!(
                        "model {}'s images cannot be read: {reason}; its textures draw magenta",
                        path.as_str()
                    );
                    continue;
                }
            };
            if prepared.images.len() != expected {
                log::info!(
                    "model {} changed while its images waited: reading it whole",
                    path.as_str()
                );
                let previous = self.store.get_mut(handle).map(std::mem::take);
                let asset = self.install(&path, prepared, previous.as_ref(), sinks);
                if let Some(slot) = self.store.get_mut(handle) {
                    *slot = asset;
                    installed += 1;
                }
                continue;
            }
            let sink = sinks
                .images
                .as_mut()
                .expect("checked at the top, and installing never takes it");
            let textures = upload(&self.root, prepared.images, sink);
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
