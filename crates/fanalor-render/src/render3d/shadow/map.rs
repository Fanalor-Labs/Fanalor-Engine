//! The shadow map: a `Depth32Float` 2D array, one layer per cascade and
//! the lamps' after them.

use super::holds::ShadowLayers;

/// The shadow map's format: a 32-bit float, core on every backend, WebGL2
/// included, and comparable through a sampler everywhere.
pub const SHADOW_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// What a cascade's layer is cleared to: the far face. **Standard depth**,
/// not the main pass's reversed Z: a cascade is orthographic, its depth
/// linear, so reversed Z's evening out of a perspective's precision buys
/// nothing, and 0 at the light lets a caster in front of the box be
/// flattened onto it by `max(z, 0)`.
pub const SHADOW_CLEAR: f32 = 1.0;

/// The shadow pass's depth test: nearer the light wins.
pub const SHADOW_DEPTH_COMPARE: wgpu::CompareFunction = wgpu::CompareFunction::LessEqual;

/// What the lit shader's comparison asks: lit where the receiver is no
/// farther from the light than what the map holds.
pub const SHADOW_SAMPLE_COMPARE: wgpu::CompareFunction = wgpu::CompareFunction::LessEqual;

/// A `resolution`² `Depth32Float` array: drawn a layer at a time by the
/// shadow pass, sampled whole by the lit shader. Two to five layers: never
/// one, nor the six GL would take for a cube.
#[derive(Debug)]
pub struct ShadowMap3D {
    texture: wgpu::Texture,
    array: wgpu::TextureView,
    layers: Vec<wgpu::TextureView>,
    holds: ShadowLayers,
    resolution: u32,
}

impl ShadowMap3D {
    /// A map of `resolution`² texels a layer (at least 1) and room for
    /// `cascades` cascades, [`MAX_CASCADES`](super::MAX_CASCADES) at most,
    /// and no lamps: at least two layers, as GL makes an array of one no
    /// array.
    pub fn new(device: &wgpu::Device, resolution: u32, cascades: u32) -> Self {
        let holds = ShadowLayers {
            cascades: cascades as usize,
            lamps: false,
        };
        Self::holding(device, resolution, holds)
    }

    /// A map of `resolution`² texels a layer (at least 1) with the layers
    /// of `holds`.
    pub(super) fn holding(device: &wgpu::Device, resolution: u32, holds: ShadowLayers) -> Self {
        let resolution = resolution.max(1);
        let count = holds.count() as u32;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("shadow-map-3d"),
            size: wgpu::Extent3d {
                width: resolution,
                height: resolution,
                depth_or_array_layers: count,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: SHADOW_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let array = texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("shadow-map-3d"),
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let layers = (0..count)
            .map(|layer| {
                texture.create_view(&wgpu::TextureViewDescriptor {
                    label: Some("shadow-cascade-3d"),
                    dimension: Some(wgpu::TextureViewDimension::D2),
                    base_array_layer: layer,
                    array_layer_count: Some(1),
                    ..Default::default()
                })
            })
            .collect();
        Self {
            texture,
            array,
            layers,
            holds,
            resolution,
        }
    }

    /// The comparison sampler the lit shader reads a map through:
    /// [`SHADOW_SAMPLE_COMPARE`], filtered linearly — four texels' answers
    /// blended, which the shader's taps add up to PCF — and clamped, so a
    /// tap past the edge reads the edge.
    pub fn sampler(device: &wgpu::Device) -> wgpu::Sampler {
        device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shadow-3d"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            compare: Some(SHADOW_SAMPLE_COMPARE),
            ..Default::default()
        })
    }

    /// The whole array, as the lit shader binds it.
    pub fn array(&self) -> &wgpu::TextureView {
        &self.array
    }

    /// Layer `cascade`, as the shadow pass draws it; `None` past the last.
    pub fn layer(&self, cascade: usize) -> Option<&wgpu::TextureView> {
        self.layers.get(cascade)
    }

    /// What it has layers for.
    pub(super) fn holds(&self) -> ShadowLayers {
        self.holds
    }

    /// The layer the lamps' tiles are on and its number, when it has one:
    /// the last.
    pub fn lamp_layer(&self) -> Option<(&wgpu::TextureView, usize)> {
        let at = self.holds.lamp_layer()?;
        Some((self.layers.get(at)?, at))
    }

    /// How many layers it holds.
    pub fn layers(&self) -> usize {
        self.layers.len()
    }

    /// Its side, in texels.
    pub fn resolution(&self) -> u32 {
        self.resolution
    }

    /// The texture: for a test or a debug view reading a layer back.
    pub fn texture(&self) -> &wgpu::Texture {
        &self.texture
    }
}
