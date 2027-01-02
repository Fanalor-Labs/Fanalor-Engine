//! A picture's smaller levels (mipmaps), made on the CPU from its pixels:
//! no device, so on any thread, and the same on every backend.
//!
//! Each level is the one before averaged two texels by two — three, on a
//! side that is odd, the outer ones in part — in the numbers the surface
//! reads: linear light for a colour, vectors for a normal map. The averages
//! are kept unrounded from level to level, so the last is the mean of the
//! whole picture and not of eleven roundings.

mod coverage;
mod encoding;
mod pyramid;
mod resize;

use super::{DecodedImage, TextureUse};
use coverage::Coverage;
use encoding::Encoding;
use pyramid::{feed, Level};

pub use resize::resized;

/// Every level of `image` under its own, largest first, down to one texel:
/// half a side each, rounded down, as the GPU counts them. Averaged for a
/// surface reading it as `read_as`. None for a picture of one texel, or one
/// whose pixels do not match its size (which the upload refuses).
pub fn mip_levels(image: &DecodedImage, read_as: TextureUse) -> Vec<DecodedImage> {
    levels_of(image, meaning_of(read_as, is_opaque(image)))
}

fn levels_of(image: &DecodedImage, read_as: TextureUse) -> Vec<DecodedImage> {
    let (width, height) = (image.width as usize, image.height as usize);
    if width == 0 || height == 0 || image.rgba.len() != width * height * 4 {
        return Vec::new();
    }
    // A cut-out nothing of is cut keeps its alpha as it averages.
    let mut coverage = match read_as {
        TextureUse::CutOut { least } if least > 0 => Some(Coverage::at(least)),
        _ => None,
    };
    let mut levels = Vec::new();
    let mut over = (width, height);
    while over != (1, 1) {
        let level = Level::under(over, coverage.is_some());
        over = (level.width, level.height);
        levels.push(level);
    }
    let encoding = Encoding::of(read_as);
    let mut row = Vec::with_capacity(width);
    for (y, bytes) in image.rgba.chunks_exact(width * 4).enumerate() {
        if let Some(coverage) = &mut coverage {
            coverage.count(bytes);
        }
        encoding.decode(bytes, &mut row);
        feed(&mut levels, &encoding, y, &row);
    }
    levels
        .into_iter()
        .map(|mut level| {
            if let (Some(coverage), Some(alphas)) = (&coverage, &level.alphas) {
                coverage.keep(alphas, &mut level.rgba);
            }
            DecodedImage {
                rgba: level.rgba,
                width: level.width as u32,
                height: level.height as u32,
            }
        })
        .collect()
}

/// Whether every texel is opaque: then a colour is averaged the same way
/// whatever reads its alpha.
fn is_opaque(image: &DecodedImage) -> bool {
    image.rgba.iter().skip(3).step_by(4).all(|&a| a == 255)
}

/// `read_as`, or the plain colour it comes to on a picture that is `opaque`.
fn meaning_of(read_as: TextureUse, opaque: bool) -> TextureUse {
    if opaque && read_as.is_color() {
        TextureUse::Color
    } else {
        read_as
    }
}

/// A picture's levels made for what reads it, waiting to be uploaded with
/// it ([`Texture::from_levels`](super::Texture::from_levels)).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextureLevels {
    read_as: TextureUse,
    opaque: bool,
    /// The picture's own size: what they are levels of.
    base: (u32, u32),
    levels: Vec<DecodedImage>,
}

impl TextureLevels {
    /// The levels of `image` for a surface reading it as `read_as`:
    /// [`mip_levels`], on any thread.
    pub fn of(image: &DecodedImage, read_as: TextureUse) -> Self {
        let opaque = is_opaque(image);
        let read_as = meaning_of(read_as, opaque);
        Self {
            read_as,
            opaque,
            base: (image.width, image.height),
            levels: levels_of(image, read_as),
        }
    }

    /// The levels of `image` for each of `uses`, each made once: two that
    /// come to the same on this picture — every colour use of an opaque one
    /// — share theirs.
    pub fn of_each(image: &DecodedImage, uses: &[TextureUse]) -> Vec<Self> {
        let mut made: Vec<Self> = Vec::new();
        for &read_as in uses {
            if !made.iter().any(|levels| levels.serves(read_as)) {
                made.push(Self::of(image, read_as));
            }
        }
        made
    }

    /// Whether they are the levels a surface reading the picture as
    /// `read_as` wants.
    pub fn serves(&self, read_as: TextureUse) -> bool {
        meaning_of(read_as, self.opaque) == self.read_as
    }

    /// What they were made for; the plain colour for any colour of an
    /// opaque picture.
    pub fn read_as(&self) -> TextureUse {
        self.read_as
    }

    pub(super) fn is_opaque(&self) -> bool {
        self.opaque
    }

    /// The levels under the picture itself, the largest first.
    pub fn levels(&self) -> &[DecodedImage] {
        &self.levels
    }

    /// The size of the picture they are the levels of.
    pub(super) fn made_for(&self) -> (u32, u32) {
        self.base
    }
}

#[cfg(test)]
mod tests;
