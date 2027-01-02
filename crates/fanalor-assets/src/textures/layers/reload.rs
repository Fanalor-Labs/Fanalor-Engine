//! A file changed under the textures whose layers it is in.

use fanalor_render::wgpu::{Device, Queue};

use super::super::Textures;
use super::make::Plan;
use crate::models::ModelLabel;
use crate::path::AssetPath;

/// Whether `image` is read from the file at `path`: it is that file, or an
/// image inside that model.
fn is_from(image: &AssetPath, path: &AssetPath) -> bool {
    image == path || ModelLabel::split(image).is_some_and(|(model, _)| model == *path)
}

impl Textures {
    /// Reads `path` again for every texture with a layer of it, and writes
    /// that layer alone; answers whether any was. Where its new size changes
    /// the texture's — it is the first — the texture is made again off the
    /// frame, drawn as it was until then. A file that does not read changes
    /// nothing, as [`reload`](Self::reload) has it.
    pub fn reload_layers(&mut self, device: &Device, queue: &Queue, path: &AssetPath) -> bool {
        let named = |images: &[Option<AssetPath>]| -> Vec<usize> {
            let at = |(at, image): (usize, &Option<AssetPath>)| {
                image
                    .as_ref()
                    .filter(|image| is_from(image, path))
                    .map(|_| at)
            };
            images.iter().enumerate().filter_map(at).collect()
        };
        // One under way may have read the file as it was: it starts again.
        for making in &mut self.layers.making {
            if !named(&making.of().images).is_empty() {
                making.restart();
            }
        }
        let lists: Vec<(Vec<Option<AssetPath>>, Vec<usize>)> = self
            .layers
            .made
            .keys()
            .map(|images| (images.clone(), named(images)))
            .filter(|(_, at)| !at.is_empty())
            .collect();
        let largest = device.limits().max_texture_dimension_2d;
        let mut changed = false;
        for (images, at) in lists {
            let files = self.files_of(&images);
            let size = Plan::read(&files, largest).size;
            let mut size_changed = false;
            let sets = self.layers.made.get_mut(&images).into_iter().flatten();
            for made in sets {
                let Some(texture) = made.texture.as_mut() else {
                    made.stale = true;
                    continue;
                };
                let same = size == (texture.width(), texture.height());
                for &layer in &at {
                    let read = files.read(layer, size, made.read_as);
                    let written = read.map_err(|e| e.to_string()).and_then(|read| {
                        changed = true;
                        if !same {
                            made.stale = true;
                            size_changed = true;
                            return Ok(None);
                        }
                        let written = read.write(queue, texture, layer);
                        written.map(|()| read.note(size)).map_err(|e| e.to_string())
                    });
                    match written {
                        Ok(note) => note.iter().for_each(|note| log::warn!("{note}")),
                        Err(e) => log::warn!("{e}; keeping layer {layer} as it was"),
                    }
                }
            }
            if size_changed {
                // Made again of them all: what is wrong is said again.
                self.layers.said.remove(&images);
            }
        }
        if changed {
            log::info!(
                "reloaded {} in the textures it is a layer of",
                path.as_str()
            );
        }
        changed
    }
}
