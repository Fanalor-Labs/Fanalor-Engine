//! A CPU copy of every texture egui itself uploaded — the font atlas —
//! kept so a backend made again on a new device can upload them again:
//! egui sends a texture whole once, then only its changes, and never again
//! unless its contents start over.
//!
//! The views the application registers are not mirrored: their owners
//! point them again ([`EguiBackend::update_view`](super::EguiBackend::update_view)).

use std::collections::HashMap;
use std::sync::Arc;

use epaint::textures::TextureOptions;
use epaint::{ColorImage, ImageData, ImageDelta, TextureId};

/// Each managed texture's whole image and options, as egui last left them.
#[derive(Default)]
pub(super) struct Mirror {
    images: HashMap<TextureId, (Arc<ColorImage>, TextureOptions)>,
}

impl Mirror {
    /// Applies `delta` to `id`'s copy: a whole image replaces it, a patch
    /// is copied into it. A patch of an image never sent whole is ignored,
    /// as the GPU side ignores it.
    pub(super) fn apply(&mut self, id: TextureId, delta: &ImageDelta) {
        let ImageData::Color(image) = &delta.image;
        let Some(pos) = delta.pos else {
            self.images.insert(id, (Arc::clone(image), delta.options));
            return;
        };
        let Some((whole, options)) = self.images.get_mut(&id) else {
            return;
        };
        *options = delta.options;
        let whole = Arc::make_mut(whole);
        let [width, _] = whole.size;
        for (row, line) in image.pixels.chunks(image.size[0].max(1)).enumerate() {
            let start = (pos[1] + row) * width + pos[0];
            let Some(target) = whole.pixels.get_mut(start..start + line.len()) else {
                // A patch reaching past the image egui sent: egui grows its
                // atlas with a whole image, so this is not one of its own.
                log::warn!("egui patched {id:?} outside its image; the copy keeps the rest");
                return;
            };
            target.copy_from_slice(line);
        }
    }

    /// Forgets `id`: egui freed it.
    pub(super) fn free(&mut self, id: TextureId) {
        self.images.remove(&id);
    }

    /// Every copy as the whole-image delta that makes it again.
    pub(super) fn whole(&self) -> Vec<(TextureId, ImageDelta)> {
        self.images
            .iter()
            .map(|(id, (image, options))| (*id, ImageDelta::full(Arc::clone(image), *options)))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use epaint::Color32;

    fn image(width: usize, height: usize, color: Color32) -> Arc<ColorImage> {
        Arc::new(ColorImage::new(
            [width, height],
            vec![color; width * height],
        ))
    }

    #[test]
    fn a_patch_lands_in_the_whole_copy() {
        let mut mirror = Mirror::default();
        let id = TextureId::Managed(0);
        let options = TextureOptions::LINEAR;
        mirror.apply(id, &ImageDelta::full(image(4, 4, Color32::BLACK), options));
        mirror.apply(
            id,
            &ImageDelta::partial([1, 2], image(2, 1, Color32::WHITE), options),
        );
        let whole = mirror.whole();
        assert_eq!(whole.len(), 1, "one texture");
        let ImageData::Color(copy) = &whole[0].1.image;
        let white: Vec<usize> = copy
            .pixels
            .iter()
            .enumerate()
            .filter(|(_, p)| **p == Color32::WHITE)
            .map(|(i, _)| i)
            .collect();
        assert_eq!(white, vec![9, 10], "row 2, columns 1 and 2 of 4");
        assert_eq!(whole[0].1.pos, None, "handed back whole");
    }

    #[test]
    fn a_freed_texture_is_forgotten() {
        let mut mirror = Mirror::default();
        let id = TextureId::Managed(3);
        mirror.apply(
            id,
            &ImageDelta::full(image(1, 1, Color32::RED), TextureOptions::LINEAR),
        );
        mirror.free(id);
        assert_eq!(mirror.whole().len(), 0);
    }
}
