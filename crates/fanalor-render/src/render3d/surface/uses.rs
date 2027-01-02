//! What each slot of a surface reads its picture as: what the smaller
//! levels of it are made for.

use super::custom::TextureSpace;
use super::standard::{AlphaMode, StandardSurface};
use crate::texture::TextureUse;

impl StandardSurface {
    /// What the base colour's picture is read as: a plain colour where the
    /// surface is opaque and its alpha hides nothing, one seen through its
    /// alpha where it is blended, and where it is masked one cut at what
    /// the cutoff comes to on the picture, whose alpha `base_color`'s
    /// multiplies. (A mesh's tint multiplies it too, and is its own: it is
    /// not counted.)
    pub fn base_color_use(&self) -> TextureUse {
        colour_use(self.alpha, self.base_color[3])
    }

    /// What one of a custom surface's own pictures is read as. A colour is
    /// read as the base colour's, since a masked or blended surface's alpha
    /// may come from any of them; data, a normal map among it, as numbers:
    /// the file does not say which it is.
    pub fn custom_use(&self, space: TextureSpace) -> TextureUse {
        match space {
            TextureSpace::Color => colour_use(self.alpha, 1.0),
            TextureSpace::Data => TextureUse::Data,
        }
    }
}

fn colour_use(alpha: AlphaMode, factor: f32) -> TextureUse {
    match (alpha.cutoff(), alpha) {
        (Some(cutoff), _) => TextureUse::cut_out(cutoff / factor),
        (None, AlphaMode::Blend) => TextureUse::Translucent,
        (None, _) => TextureUse::Color,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn surface(alpha: AlphaMode, factor: f32) -> StandardSurface {
        StandardSurface {
            alpha,
            base_color: [1.0, 1.0, 1.0, factor],
            ..StandardSurface::DEFAULT
        }
    }

    #[test]
    fn a_colour_is_read_as_its_surface_s_alpha_says() {
        let opaque = surface(AlphaMode::Opaque, 1.0);
        assert_eq!(opaque.base_color_use(), TextureUse::Color);
        assert_eq!(opaque.custom_use(TextureSpace::Color), TextureUse::Color);
        assert_eq!(opaque.custom_use(TextureSpace::Data), TextureUse::Data);
        let blended = surface(AlphaMode::Blend, 0.5);
        assert_eq!(blended.base_color_use(), TextureUse::Translucent);
        let masked = surface(AlphaMode::Mask(0.5), 1.0);
        assert_eq!(masked.base_color_use(), TextureUse::CutOut { least: 128 });
        assert_eq!(
            masked.custom_use(TextureSpace::Color),
            TextureUse::CutOut { least: 128 }
        );
        assert_eq!(masked.custom_use(TextureSpace::Data), TextureUse::Data);
    }

    /// The shader cuts the picture's alpha times the factor: 0.25 of a
    /// half-strength picture is 0.5 of the picture.
    #[test]
    fn the_cutoff_is_what_it_comes_to_on_the_picture() {
        let cut = |cutoff, factor| surface(AlphaMode::Mask(cutoff), factor).base_color_use();
        assert_eq!(cut(0.25, 0.5), TextureUse::CutOut { least: 128 });
        assert_eq!(cut(0.5, 0.0), TextureUse::CutOut { least: 255 });
        assert_eq!(cut(0.0, 0.0), TextureUse::CutOut { least: 0 });
        assert_eq!(cut(0.0, 1.0), TextureUse::CutOut { least: 0 });
    }
}
