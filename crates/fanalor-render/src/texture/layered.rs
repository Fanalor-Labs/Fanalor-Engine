//! Several pictures in one texture, a layer each: what a shader reads as a
//! `texture_2d_array`, for one of the textures a stage may sample whatever
//! their number (docs/decisions/189-a-materials-texture-may-hold-layers.md).

use super::array::texture_array;
use super::chains::format_of;
use super::upload::write_layer;
use super::{decode, DecodedImage, TextureError, TextureUse};

/// The most layers a texture may have: what WebGPU guarantees, and WebGL2's
/// limits with it. The most asked for, the one added for GL counted, is no
/// more.
pub const MAX_TEXTURE_LAYERS: u32 = 256;

/// A texture of several pictures of one size, each with its smaller levels,
/// all read as one thing ([`TextureUse`]).
///
/// One copy of the pixels on every backend: what reads them is known when it
/// is made, so nothing has to see them both as sRGB and as they are.
#[derive(Debug)]
pub struct LayeredTexture {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    read_as: TextureUse,
    size: (u32, u32),
    layers: u32,
}

impl LayeredTexture {
    /// A texture of `layers` pictures `size` across and down, for a surface
    /// reading them as `read_as`: transparent black until
    /// [`write`](Self::write) fills each.
    pub fn new(
        device: &wgpu::Device,
        label: &str,
        read_as: TextureUse,
        size: (u32, u32),
        layers: u32,
    ) -> Result<Self, TextureError> {
        let limits = device.limits();
        decode::check_size(size.0, size.1, limits.max_texture_dimension_2d)?;
        let max = limits.max_texture_array_layers.min(MAX_TEXTURE_LAYERS);
        if layers == 0 || layers > max {
            return Err(TextureError::Layers { layers, max });
        }
        let extent = wgpu::Extent3d {
            width: size.0,
            height: size.1,
            depth_or_array_layers: layers,
        };
        let texture = texture_array(
            device,
            &wgpu::TextureDescriptor {
                label: Some(label),
                size: extent,
                mip_level_count: levels_under(size).count() as u32 + 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: format_of(read_as),
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            },
        );
        Ok(Self {
            view: view_of(&texture),
            texture,
            read_as,
            size,
            layers,
        })
    }

    /// One white layer of one texel: what a slot for layers reads with none
    /// in it.
    pub fn white(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let mut white = Self::new(device, "white-layers", TextureUse::Color, (1, 1), 1)
            .expect("one texel in one layer fits every device");
        let texel = DecodedImage {
            rgba: vec![255; 4],
            width: 1,
            height: 1,
        };
        white
            .write(queue, 0, &texel, &[])
            .expect("one texel is one texel");
        white
    }

    /// Puts `image` in `layer`, `levels` under it
    /// ([`mip_levels`](super::mip_levels) of it, read as this is). Whatever
    /// draws through the [`view`](Self::view) it had is to be made again:
    /// it has another, so that what was drawn of the old pixels can be told.
    pub fn write(
        &mut self,
        queue: &wgpu::Queue,
        layer: u32,
        image: &DecodedImage,
        levels: &[DecodedImage],
    ) -> Result<(), TextureError> {
        if layer >= self.layers {
            return Err(TextureError::Layers {
                layers: layer.saturating_add(1),
                max: self.layers,
            });
        }
        let sizes = std::iter::once(self.size).chain(levels_under(self.size));
        let given = || std::iter::once(image).chain(levels);
        let other = sizes
            .clone()
            .zip(given())
            .find(|(size, level)| *size != (level.width, level.height));
        if let Some((size, level)) = other {
            return Err(TextureError::LevelsMismatch {
                made_for: (level.width, level.height),
                size,
            });
        }
        if sizes.count() != given().count() {
            return Err(TextureError::LevelsMismatch {
                made_for: (image.width, image.height),
                size: self.size,
            });
        }
        for level in given() {
            let expected = level.width as usize * level.height as usize * 4;
            if level.rgba.len() != expected {
                return Err(TextureError::SizeMismatch {
                    expected,
                    actual: level.rgba.len(),
                    width: level.width,
                    height: level.height,
                });
            }
        }
        let put = |at| write_layer(queue, &self.texture, at, self.size, &image.rgba, levels);
        put(layer);
        if layer + 1 == self.layers {
            // The one GL needed is the last again: a shader that asks for a
            // layer past the last gets the last, as it would of an array of
            // the count it was told.
            (self.layers..self.texture.depth_or_array_layers()).for_each(put);
        }
        self.view = view_of(&self.texture);
        Ok(())
    }

    /// Every layer and every level, as a surface samples them.
    pub fn view(&self) -> &wgpu::TextureView {
        &self.view
    }

    /// What its pictures are read as: whether they are decoded from sRGB,
    /// and how their levels were averaged.
    pub fn read_as(&self) -> TextureUse {
        self.read_as
    }

    /// Across, in texels.
    pub fn width(&self) -> u32 {
        self.size.0
    }

    /// Down, in texels.
    pub fn height(&self) -> u32 {
        self.size.1
    }

    /// How many pictures it holds. The GPU's texture may have one layer
    /// more: `textureNumLayers` in a shader counts it, and a surface's
    /// shader has the true count as a constant instead
    /// ([`compose_surface`](crate::render3d::compose_surface)).
    pub fn layers(&self) -> u32 {
        self.layers
    }
}

/// The sizes of the levels under a picture of `size`, as the GPU counts
/// them, down to one texel.
fn levels_under(size: (u32, u32)) -> impl Iterator<Item = (u32, u32)> + Clone {
    std::iter::successors(Some(size), |&(width, height)| {
        (width.max(height) > 1).then(|| ((width / 2).max(1), (height / 2).max(1)))
    })
    .skip(1)
}

fn view_of(texture: &wgpu::Texture) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    })
}
