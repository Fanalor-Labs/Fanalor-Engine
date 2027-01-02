//! Textures, samplers and their bind group.

pub(crate) mod array;
mod chains;
mod decode;
mod error;
mod layered;
mod layout;
mod levels;
mod upload;
mod usage;

pub use decode::{
    decode_image, decode_image_within, decode_png, image_size, DecodedImage, MAX_DECODE_SIDE,
};
pub use error::TextureError;
pub use layered::{LayeredTexture, MAX_TEXTURE_LAYERS};
pub use layout::bind_group_layout;
pub use levels::{mip_levels, resized, TextureLevels};
pub use upload::reinterprets_srgb;
pub use usage::TextureUse;

/// How a texture is filtered when it does not map 1:1 to pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Filter {
    /// Smooth. The right default for photographic art.
    #[default]
    Linear,
    /// Blocky. The right choice for pixel art, where `Linear` turns crisp
    /// sprites into mush.
    Nearest,
}

impl From<Filter> for wgpu::FilterMode {
    fn from(filter: Filter) -> Self {
        match filter {
            Filter::Linear => Self::Linear,
            Filter::Nearest => Self::Nearest,
        }
    }
}

/// The format every loaded texture takes.
///
/// Srgb, not Unorm: image files store gamma-encoded colour, and this format
/// makes the GPU convert to linear on every sample. Getting it wrong makes
/// everything look washed out.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

/// A 2D texture with the sampler it is drawn through, and — for the
/// surfaces that show it — its smaller levels
/// ([`from_levels`](Self::from_levels)).
#[derive(Debug)]
pub struct Texture {
    view: wgpu::TextureView,
    /// The same pixels seen as non-sRGB, for a consumer that converts itself.
    ///
    /// The pair exists for the same reason [`RenderTarget`](crate::RenderTarget)
    /// carries one: egui blends in gamma space and converts at the end of its
    /// shader, so letting the sampler convert as well darkens every mid-tone,
    /// and nothing reports it.
    raw_view: wgpu::TextureView,
    sampler: wgpu::Sampler,
    width: u32,
    height: u32,
    /// Whether it shows a render target ([`of_target`](Self::of_target)).
    drawn_into: bool,
    /// The levels made for surfaces, by what each reads the picture as.
    chains: Vec<chains::Chain>,
}

impl Texture {
    /// Uploads tightly packed RGBA8 pixels. An image with no pixels, or a
    /// side over the device's `max_texture_dimension_2d`, is refused with
    /// [`TextureError::Size`] before anything is made.
    pub fn from_rgba8(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        label: &str,
        rgba: &[u8],
        width: u32,
        height: u32,
        filter: Filter,
    ) -> Result<Self, TextureError> {
        let pixels = (rgba, (width, height));
        Self::from_parts(device, queue, label, pixels, &[], filter)
    }

    /// Decodes a PNG and uploads it.
    pub fn from_png(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        label: &str,
        bytes: &[u8],
        filter: Filter,
    ) -> Result<Self, TextureError> {
        Self::from_decoded(device, queue, label, &decode_png(bytes)?, filter)
    }

    /// Uploads pixels [`decode_png`] produced.
    pub fn from_decoded(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        label: &str,
        image: &DecodedImage,
        filter: Filter,
    ) -> Result<Self, TextureError> {
        Self::from_rgba8(
            device,
            queue,
            label,
            &image.rgba,
            image.width,
            image.height,
            filter,
        )
    }

    /// A 1x1 opaque white texture.
    ///
    /// Multiplying vertex colour by white is a no-op, so untextured geometry
    /// can go through the textured pipeline unchanged. That is what keeps
    /// there from being a second pipeline just for flat colour.
    pub fn white(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        Self::from_rgba8(
            device,
            queue,
            "white",
            &[255, 255, 255, 255],
            1,
            1,
            Filter::Nearest,
        )
        .expect("1x1 white texture has a valid size")
    }

    /// The pixels of `target`, sampled as a sprite's texture: what a
    /// camera drawing into a render texture is shown through. The texture is
    /// the target's own — what the camera draws, the sprite shows — so it
    /// must not outlive the target, nor be drawn while the target is drawn
    /// into.
    pub fn of_target(device: &wgpu::Device, target: &crate::RenderTarget, filter: Filter) -> Self {
        let texture = target.texture().clone();
        let format = target.format();
        let raw = if reinterprets_srgb(device) {
            format.remove_srgb_suffix()
        } else {
            format
        };
        Self {
            view: texture.create_view(&wgpu::TextureViewDescriptor::default()),
            raw_view: texture.create_view(&wgpu::TextureViewDescriptor {
                format: Some(raw),
                ..Default::default()
            }),
            sampler: sampler(device, "render-texture", filter),
            width: target.width(),
            height: target.height(),
            drawn_into: true,
            chains: Vec::new(),
        }
    }

    /// Whether its pixels are a render target's, and so change without it
    /// being made again; any other texture's are as they were uploaded.
    pub fn is_drawn_into(&self) -> bool {
        self.drawn_into
    }

    /// Width, in texels.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Height, in texels.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// The view a draw samples colour through: sRGB, so a texel reaches the
    /// shader linear. A base-colour or emissive map is read this way; data
    /// (a normal or metallic-roughness map) through [`raw_view`](Self::raw_view).
    pub fn view(&self) -> &wgpu::TextureView {
        &self.view
    }

    /// The non-sRGB view of the same pixels.
    ///
    /// What egui must sample — an editor thumbnail goes through egui's shader,
    /// which converts at the end, so sampling the sRGB view there converts
    /// twice. The scene's own draws use the bind group, which holds the sRGB
    /// view, because the sprite pipeline does not convert.
    pub fn raw_view(&self) -> &wgpu::TextureView {
        &self.raw_view
    }

    /// Binds this texture and its sampler against [`bind_group_layout`].
    pub fn create_bind_group(
        &self,
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
    ) -> wgpu::BindGroup {
        self.bind(device, layout, &self.view, "texture-bind-group")
    }

    /// Binds the [`raw_view`](Self::raw_view) and the sampler against
    /// [`bind_group_layout`]: what a texture holding data rather than colour
    /// — a normal map — is sampled through, so its bytes arrive as written
    /// instead of decoded from sRGB.
    pub fn create_raw_bind_group(
        &self,
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
    ) -> wgpu::BindGroup {
        self.bind(device, layout, &self.raw_view, "raw-texture-bind-group")
    }

    fn bind(
        &self,
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        view: &wgpu::TextureView,
        label: &str,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        })
    }
}

/// The sampler a sprite is drawn through: clamped, and of the level it is
/// given alone.
fn sampler(device: &wgpu::Device, label: &str, filter: Filter) -> wgpu::Sampler {
    let filter = wgpu::FilterMode::from(filter);
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some(label),
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        address_mode_w: wgpu::AddressMode::ClampToEdge,
        mag_filter: filter,
        min_filter: filter,
        // Distinct type in wgpu 30, not FilterMode. The views it reads show
        // one level (`Texture::view`), so there is nothing to choose.
        mipmap_filter: wgpu::MipmapFilterMode::Nearest,
        ..Default::default()
    })
}

#[cfg(test)]
mod tests;
