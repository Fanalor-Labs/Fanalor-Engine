//! A model's images into the texture store: when it is installed with a
//! device, when a device arrives for a model loaded without one, or when
//! the device they were on is made again.

use std::path::Path;

use fanalor_gltf::Limits;
use fanalor_jobs::JobPool;
use fanalor_render::texture::{decode_image_within, Texture, MAX_DECODE_SIDE};

use super::asset::ImageSink;
use super::prepare::{prepare, PreparedImage, Refused};
use super::{ModelSinks, Models};
use crate::error::AssetError;
use crate::handle::Handle;
use crate::path::AssetPath;
use crate::textures::{DecodedTexture, Picture};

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
            let textures = upload(&self.root, prepared.images, sink, &self.limits);
            if let Some(asset) = self.store.get_mut(handle) {
                asset.images = textures;
                installed += 1;
            }
        }
        installed
    }
}

/// How many images are decoded at once, on as many cores: a model's are
/// never all in memory as pixels together.
const AT_ONCE: usize = 4;

/// An image on its way into the store.
struct Slot {
    image: PreparedImage,
    /// Whether the store has it already, a file beside the model.
    loaded: bool,
    made: Option<Made>,
}

/// What an image was decoded to.
enum Made {
    /// One inside the model.
    Inside(Result<Picture, AssetError>),
    /// A file beside it.
    Beside(DecodedTexture),
}

/// Decodes and uploads `images` — each embedded one's bytes, or a file
/// beside the model — with the smaller levels the model's materials read,
/// and answers their handles, in order.
///
/// [`AT_ONCE`] decoded, uploaded and dropped at a time — one where there
/// are no threads — each held to the device's largest texture. `limits` are
/// what the model was read under, for reading an image of it again.
pub(super) fn upload(
    root: &Path,
    images: Vec<PreparedImage>,
    sink: &mut ImageSink<'_>,
    limits: &Limits,
) -> Vec<Handle<Texture>> {
    let max_side = sink
        .device
        .limits()
        .max_texture_dimension_2d
        .min(MAX_DECODE_SIDE);
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    let at_once = cores.min(AT_ONCE).min(images.len().max(1));
    let jobs = JobPool::new(at_once - 1);
    let mut images = images.into_iter().peekable();
    let mut handles = Vec::with_capacity(images.len());
    while images.peek().is_some() {
        let mut slots: Vec<Slot> = images
            .by_ref()
            .take(at_once)
            .map(|mut image| {
                // What another material read an earlier load of it as.
                for read_as in sink.textures.level_uses(&image.path) {
                    if !image.uses.contains(&read_as) {
                        image.uses.push(read_as);
                    }
                }
                Slot {
                    loaded: image.encoded.is_none() && !sink.textures.needs_decode(&image.path),
                    image,
                    made: None,
                }
            })
            .collect();
        jobs.for_each_chunk_mut(&mut slots, 1, |_, chunk| {
            for Slot {
                image,
                loaded,
                made,
            } in chunk
            {
                *made = match &image.encoded {
                    Some(bytes) => Some(Made::Inside(decode(root, image, bytes, max_side))),
                    None if *loaded => None,
                    None => Some(Made::Beside(DecodedTexture::decode_for(
                        root,
                        image.path.clone(),
                        &image.uses,
                    ))),
                };
            }
        });
        let ImageSink {
            textures,
            device,
            queue,
        } = sink.reborrow();
        handles.extend(slots.into_iter().map(|slot| {
            let PreparedImage { path, uses, .. } = slot.image;
            match slot.made {
                Some(Made::Inside(picture)) => {
                    textures.provide_picture(device, queue, &path, picture, limits)
                }
                // Two images of a model may be one file: the first stays.
                Some(Made::Beside(decoded)) => textures.admit_decoded(device, queue, decoded),
                None => textures.load_for(device, queue, &path, &uses),
            }
        }));
    }
    handles
}

fn decode(
    root: &Path,
    image: &PreparedImage,
    bytes: &[u8],
    max_side: u32,
) -> Result<Picture, AssetError> {
    decode_image_within(bytes, max_side)
        .map(|pixels| Picture::of(pixels, &image.uses))
        .map_err(|source| AssetError::Decode {
            path: root.join(image.path.as_str()),
            source,
        })
}
