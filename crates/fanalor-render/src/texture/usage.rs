//! What a surface reads a picture as: what its smaller levels are averaged
//! by.

/// What one slot of a surface reads a picture as. A picture does not say:
/// the same PNG may be a colour to one material and numbers to another, and
/// averaging its texels is only right for one of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextureUse {
    /// A colour whose alpha hides nothing — an opaque surface's, an
    /// emissive map: averaged in linear light, its alpha on its own.
    Color,
    /// A colour seen through its alpha — a blended surface's: averaged in
    /// linear light, each texel weighing its alpha, so the colour under a
    /// texel nobody sees does not stain the edge beside it.
    Translucent,
    /// A colour cut where its alpha is under a cutoff: averaged as
    /// [`Translucent`](Self::Translucent), then each level's alpha scaled
    /// so as much of it passes the cutoff as of the picture itself. Without
    /// it a leaf or a fence thins out and vanishes with distance.
    CutOut {
        /// The least alpha drawn, in 255ths, as the picture stores it: what
        /// [`cut_out`](Self::cut_out) makes of a material's cutoff.
        least: u8,
    },
    /// A tangent-space normal map: averaged as vectors, made unit again.
    Normal,
    /// Numbers — roughness, occlusion, a mask: averaged as they are.
    Data,
}

impl TextureUse {
    /// Cut at `cutoff`, `0..=1`: every stored alpha that passes it, and no
    /// other. One that is not a number cuts nothing.
    pub fn cut_out(cutoff: f32) -> Self {
        // A cast of NaN is 0. The smallest step taken off keeps 0.2, whose
        // product with 255 lands just past 51, at 51.
        let least = (cutoff.clamp(0.0, 1.0) * 255.0 - 1e-3).ceil() as u8;
        Self::CutOut { least }
    }

    /// Whether it is read as a colour, decoded from sRGB, rather than as
    /// stored.
    pub fn is_color(self) -> bool {
        !matches!(self, Self::Normal | Self::Data)
    }

    /// How far off levels made for `self` are for a slot that reads them as
    /// `other`: 0 the same; `None` where they cannot stand in, one being a
    /// colour and the other not.
    pub(super) fn distance(self, other: Self) -> Option<u32> {
        if self == other {
            return Some(0);
        }
        match (self, other) {
            (Self::CutOut { least: a }, Self::CutOut { least: b }) => {
                Some(u32::from(a.abs_diff(b)))
            }
            _ => (self.is_color() == other.is_color()).then_some(1_000),
        }
    }
}
