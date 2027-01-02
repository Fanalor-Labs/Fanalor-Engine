//! A texture's levels on the GPU: uploaded with its picture, or made later
//! beside it, and the view a surface samples each through.
//!
//! The picture's own views ([`Texture::view`], [`Texture::raw_view`]) show
//! one level, whatever lies under it: a sprite, a glyph or a thumbnail of a
//! picture a surface also shows samples what it always did.

use super::upload::{reinterprets_srgb, upload};
use super::{decode, DecodedImage, Filter, Texture, TextureError, TextureLevels, TextureUse};
use super::{sampler, FORMAT};

/// The levels of one use, as a surface samples them.
#[derive(Debug, Clone)]
pub(super) struct Chain {
    read_as: TextureUse,
    /// Whether the picture is opaque, so any colour use is this one.
    opaque: bool,
    view: wgpu::TextureView,
}

impl Chain {
    fn serves(&self, read_as: TextureUse) -> bool {
        self.distance(read_as) == Some(0)
    }

    fn distance(&self, read_as: TextureUse) -> Option<u32> {
        if self.opaque && self.read_as.is_color() && read_as.is_color() {
            return Some(0);
        }
        self.read_as.distance(read_as)
    }
}

impl Texture {
    /// Uploads `image` and its `levels` ([`TextureLevels::of_each`]): what
    /// a surface samples through [`view_for`](Self::view_for). With none,
    /// what [`from_decoded`](Self::from_decoded) makes.
    ///
    /// The first use's levels lie in the picture's own texture, a third
    /// more memory; each further use's are a texture of their own with the
    /// picture over them, as a texture has one set. (Where the picture goes
    /// up twice, as sRGB and as it is — WebGL2 — the first colour's and the
    /// first data's each find room.)
    pub fn from_levels(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        label: &str,
        image: &DecodedImage,
        levels: &[TextureLevels],
        filter: Filter,
    ) -> Result<Self, TextureError> {
        let size = (image.width, image.height);
        Self::from_parts(device, queue, label, (&image.rgba, size), levels, filter)
    }

    /// The pixels of a picture `size` across and down, with the levels of
    /// each use given: what every texture read from pixels is made by.
    pub(super) fn from_parts(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        label: &str,
        (rgba, size): (&[u8], (u32, u32)),
        levels: &[TextureLevels],
        filter: Filter,
    ) -> Result<Self, TextureError> {
        check(device, (rgba, size), levels)?;
        let raw = FORMAT.remove_srgb_suffix();
        let reinterpret = reinterprets_srgb(device);
        let first = |color: bool| levels.iter().find(|l| l.read_as().is_color() == color);
        let (inside, inside_raw) = if reinterpret {
            (levels.first(), None)
        } else {
            (first(true), first(false))
        };
        let put = |format, view_raw, inside: Option<&TextureLevels>| {
            let under = inside.map_or(&[][..], TextureLevels::levels);
            upload(device, queue, label, format, view_raw, size, rgba, under)
        };
        let texture = put(FORMAT, reinterpret, inside);
        // The raw view reinterprets these pixels where the device can;
        // where it cannot (WebGL2), the same pixels go up a second time as
        // plain `Rgba8Unorm` — twice the memory, on the fallback path only,
        // rather than normal maps decoded as colour.
        let second = (!reinterpret).then(|| put(raw, false, inside_raw));
        let raw_texture = second.as_ref().unwrap_or(&texture);

        let mut chains = Vec::with_capacity(levels.len());
        for levels in levels {
            let is =
                |inside: Option<&TextureLevels>| inside.is_some_and(|i| std::ptr::eq(i, levels));
            let view = if is(inside) {
                all_levels(&texture, format_of(levels.read_as()))
            } else if is(inside_raw) {
                all_levels(raw_texture, raw)
            } else {
                beside(device, queue, label, (rgba, size), levels)
            };
            chains.push(Chain::new(levels, view));
        }
        Ok(Self {
            view: one_level(&texture, FORMAT),
            raw_view: one_level(raw_texture, raw),
            sampler: sampler(device, label, filter),
            width: size.0,
            height: size.1,
            drawn_into: false,
            chains,
        })
    }

    /// Adds the levels of a use this texture was made without, `image`
    /// being the pixels it holds: a texture of their own, so nothing that
    /// samples this one already changes. A use it has is left as it is.
    pub fn add_levels(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        label: &str,
        image: &DecodedImage,
        levels: &TextureLevels,
    ) -> Result<(), TextureError> {
        let size = (image.width, image.height);
        check(device, (&image.rgba, size), std::slice::from_ref(levels))?;
        if size != (self.width, self.height) {
            return Err(TextureError::LevelsMismatch {
                made_for: size,
                size: (self.width, self.height),
            });
        }
        if !self.has_levels_for(levels.read_as()) {
            let view = beside(device, queue, label, (&image.rgba, size), levels);
            self.chains.push(Chain::new(levels, view));
        }
        Ok(())
    }

    /// Lets go of the levels made for `read_as`; what still samples them
    /// keeps them until it is made again.
    pub fn drop_levels(&mut self, read_as: TextureUse) {
        self.chains.retain(|chain| chain.read_as != read_as);
    }

    /// Whether it holds the levels a surface reading it as `read_as` wants.
    pub fn has_levels_for(&self, read_as: TextureUse) -> bool {
        self.chains.iter().any(|chain| chain.serves(read_as))
    }

    /// The uses it holds levels for, in the order they came.
    pub fn level_uses(&self) -> impl ExactSizeIterator<Item = TextureUse> + '_ {
        self.chains.iter().map(|chain| chain.read_as)
    }

    /// The view a surface reading it as `read_as` samples: its levels made
    /// for that; until it has them, the nearest it does have — another
    /// cutoff's — and with none, the picture alone, as
    /// [`view`](Self::view) or [`raw_view`](Self::raw_view) shows it.
    pub fn view_for(&self, read_as: TextureUse) -> &wgpu::TextureView {
        match self.nearest_chain(read_as) {
            Some(chain) => &chain.view,
            None if read_as.is_color() => &self.view,
            None => &self.raw_view,
        }
    }

    /// How many levels [`view_for`](Self::view_for)'s view of it has: 1
    /// for the picture alone.
    pub(crate) fn level_count_for(&self, read_as: TextureUse) -> u32 {
        self.nearest_chain(read_as)
            .map_or(1, |chain| chain.view.texture().mip_level_count())
    }

    fn nearest_chain(&self, read_as: TextureUse) -> Option<&Chain> {
        self.chains
            .iter()
            .filter_map(|chain| Some((chain.distance(read_as)?, chain)))
            .min_by_key(|(distance, _)| *distance)
            .map(|(_, chain)| chain)
    }

    /// The same texture seen without its levels: for a surface showing a
    /// part of it, a frame cut from a sheet, whose smaller levels would mix
    /// in the frames beside it. Shares the pixels; copies nothing.
    pub fn one_level(&self) -> Self {
        Self {
            view: self.view.clone(),
            raw_view: self.raw_view.clone(),
            sampler: self.sampler.clone(),
            width: self.width,
            height: self.height,
            drawn_into: self.drawn_into,
            chains: Vec::new(),
        }
    }
}

impl Chain {
    fn new(levels: &TextureLevels, view: wgpu::TextureView) -> Self {
        Self {
            read_as: levels.read_as(),
            opaque: levels.is_opaque(),
            view,
        }
    }
}

/// A picture and `levels` in a texture of their own, in the one format
/// `levels` are read in.
fn beside(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    (rgba, size): (&[u8], (u32, u32)),
    levels: &TextureLevels,
) -> wgpu::TextureView {
    let format = format_of(levels.read_as());
    let texture = upload(
        device,
        queue,
        label,
        format,
        false,
        size,
        rgba,
        levels.levels(),
    );
    all_levels(&texture, format)
}

pub(super) fn format_of(read_as: TextureUse) -> wgpu::TextureFormat {
    if read_as.is_color() {
        FORMAT
    } else {
        FORMAT.remove_srgb_suffix()
    }
}

fn all_levels(texture: &wgpu::Texture, format: wgpu::TextureFormat) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor {
        format: Some(format),
        ..Default::default()
    })
}

fn one_level(texture: &wgpu::Texture, format: wgpu::TextureFormat) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor {
        format: Some(format),
        mip_level_count: Some(1),
        ..Default::default()
    })
}

/// Refuses what the GPU would: a size it cannot hold, pixels that are not
/// that size's, levels of another picture.
fn check(
    device: &wgpu::Device,
    (rgba, (width, height)): (&[u8], (u32, u32)),
    levels: &[TextureLevels],
) -> Result<(), TextureError> {
    decode::check_size(width, height, device.limits().max_texture_dimension_2d)?;
    let expected = width as usize * height as usize * 4;
    if rgba.len() != expected {
        return Err(TextureError::SizeMismatch {
            expected,
            actual: rgba.len(),
            width,
            height,
        });
    }
    match levels.iter().find(|l| l.made_for() != (width, height)) {
        Some(other) => Err(TextureError::LevelsMismatch {
            made_for: other.made_for(),
            size: (width, height),
        }),
        None => Ok(()),
    }
}
