//! One texture with layers made of its files: how large it is, each layer
//! read, resized and given its smaller levels off the GPU, and the texture
//! they are written into.

use std::path::PathBuf;
use std::sync::Arc;

use fanalor_gltf::Limits;
use fanalor_render::glam::UVec2;
use fanalor_render::texture::{
    mip_levels, resized, DecodedImage, LayeredTexture, TextureError, TextureUse,
};
use fanalor_render::wgpu::{Device, Queue};

use super::super::decode::read_again;
use super::super::image_size::image_size;
use super::TextureLayers;
use crate::error::AssetError;
use crate::models::ModelLabel;
use crate::path::AssetPath;
use crate::placeholder;

/// The files of a texture's layers, and the caps the model of one inside a
/// model is read under.
#[derive(Debug, Clone)]
pub(super) struct Files {
    pub root: PathBuf,
    pub images: Arc<[Option<(Limits, AssetPath)>]>,
}

/// How large a texture with layers is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Plan {
    pub size: (u32, u32),
}

impl Plan {
    /// As large as the first of `files` that says how large it is, no larger
    /// than `largest` a side.
    pub fn read(files: &Files, largest: u32) -> Self {
        let named = files.images.iter().flatten();
        let size = named
            .filter_map(|(caps, path)| files.size(caps, path).ok())
            .find(|size| size.min_element() > 0)
            .unwrap_or(UVec2::splat(
                match files.images.iter().any(Option::is_some) {
                    true => placeholder::SIZE,
                    // Nothing but white.
                    false => 1,
                },
            ));
        let size = size.min(UVec2::splat(largest));
        Self {
            size: (size.x, size.y),
        }
    }
}

/// One layer ready to be written, and what is to be said of its file.
#[derive(Debug)]
pub(super) struct Layer {
    image: DecodedImage,
    levels: Vec<DecodedImage>,
    wrong: Option<Wrong>,
}

#[derive(Debug)]
enum Wrong {
    /// It was of this size.
    Size(AssetPath, (u32, u32)),
    Unread(String),
}

impl Layer {
    /// What is to be said of its file, written at `size`.
    pub fn note(&self, (width, height): (u32, u32)) -> Option<String> {
        match self.wrong.as_ref()? {
            Wrong::Unread(why) => Some(why.clone()),
            Wrong::Size(path, (own_width, own_height)) => Some(format!(
                "{} is {own_width}x{own_height}, resized to {width}x{height}: the layers of a \
                 texture are one size, its first one's",
                path.as_str()
            )),
        }
    }

    /// Puts it in `texture` as its layer `at`.
    pub fn write(
        &self,
        queue: &Queue,
        texture: &mut LayeredTexture,
        at: usize,
    ) -> Result<(), TextureError> {
        texture.write(queue, at as u32, &self.image, &self.levels)
    }
}

impl Files {
    fn size(&self, caps: &Limits, path: &AssetPath) -> Result<UVec2, AssetError> {
        if ModelLabel::split(path).is_none() {
            return image_size(&self.root, path);
        }
        let image = read_again(&self.root, path, &[], caps)?.image;
        Ok(UVec2::new(image.width, image.height))
    }

    /// Layer `at` at `size`, read as `read_as`: its file, or what stands for
    /// one that will not read.
    pub fn layer(&self, at: usize, size: (u32, u32), read_as: TextureUse) -> Layer {
        match self.read(at, size, read_as) {
            Ok(layer) => layer,
            Err(e) => {
                let (image, stands) = if read_as.is_color() {
                    (checker(size), "the missing-texture checker")
                } else {
                    (white(size), "white")
                };
                Layer {
                    levels: mip_levels(&image, read_as),
                    image,
                    wrong: Some(Wrong::Unread(format!(
                        "{e}; layer {at} is {stands} instead"
                    ))),
                }
            }
        }
    }

    /// [`layer`](Self::layer), or why its file would not read.
    pub fn read(
        &self,
        at: usize,
        size: (u32, u32),
        read_as: TextureUse,
    ) -> Result<Layer, AssetError> {
        let (image, wrong) = match &self.images[at] {
            None => (white(size), None),
            Some((caps, path)) => {
                let image = read_again(&self.root, path, &[], caps)?.image;
                let own = (image.width, image.height);
                let wrong = (own != size).then(|| Wrong::Size(path.clone(), own));
                (resized(&image, size, read_as), wrong)
            }
        };
        Ok(Layer {
            levels: mip_levels(&image, read_as),
            image,
            wrong,
        })
    }
}

/// A texture being filled.
#[derive(Debug)]
pub(super) struct Building {
    texture: Option<LayeredTexture>,
    size: (u32, u32),
    notes: Vec<String>,
}

impl Building {
    /// Of `size`, for the layers of `of`.
    pub fn new(device: &Device, of: &TextureLayers, size: (u32, u32)) -> Self {
        // A list of none is one white layer, as a slot with no image.
        let layers = of.images.len().max(1) as u32;
        let mut notes = Vec::new();
        let texture = LayeredTexture::new(device, &label(of), of.read_as, size, layers)
            .map_err(|e| notes.push(format!("{}: {e}; white instead", label(of))))
            .ok();
        Self {
            texture,
            size,
            notes,
        }
    }

    /// Writes `layer` in its place.
    pub fn write(&mut self, queue: &Queue, at: usize, layer: Layer) {
        self.notes.extend(layer.note(self.size));
        if let Some(texture) = &mut self.texture {
            if let Err(e) = layer.write(queue, texture, at) {
                self.notes.push(format!("layer {at}: {e}"));
            }
        }
    }

    /// The texture, and what is to be said of its files.
    pub fn finish(self) -> (Option<LayeredTexture>, Vec<String>) {
        (self.texture, self.notes)
    }
}

/// What a texture is called in a GPU debugger and in the log: its first file
/// and how many follow.
fn label(of: &TextureLayers) -> String {
    let first = of.images.iter().flatten().next();
    let first = first.map_or("layers", AssetPath::as_str);
    match of.images.len() {
        0 | 1 => first.to_owned(),
        n => format!("{first} and {} more", n - 1),
    }
}

fn white((width, height): (u32, u32)) -> DecodedImage {
    DecodedImage {
        rgba: vec![255; width as usize * height as usize * 4],
        width,
        height,
    }
}

/// The missing-texture checker at `size`: as many checks as a picture of its
/// own shows, whatever the size of its neighbours.
fn checker((width, height): (u32, u32)) -> DecodedImage {
    let checks = placeholder::rgba();
    let side = placeholder::SIZE;
    let texel = |at: u32, of: u32| u64::from(at) * u64::from(side) / u64::from(of);
    let rgba = (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .flat_map(|(x, y)| {
            let at = (texel(y, height) * u64::from(side) + texel(x, width)) as usize * 4;
            [checks[at], checks[at + 1], checks[at + 2], checks[at + 3]]
        })
        .collect();
    DecodedImage {
        rgba,
        width,
        height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_checker_is_as_many_checks_at_any_size() {
        let own = checker((placeholder::SIZE, placeholder::SIZE));
        assert_eq!(own.rgba, placeholder::rgba());
        let large = checker((64, 32));
        let at = |x: usize, y: usize| &large.rgba[(y * 64 + x) * 4..][..3];
        assert_eq!(at(0, 0), [255, 0, 255]);
        assert_eq!(at(40, 0), [0, 0, 0]);
        assert_eq!(at(40, 20), [255, 0, 255]);
        assert_eq!(checker((1, 1)).rgba.len(), 4);
    }
}
