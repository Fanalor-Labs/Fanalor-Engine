//! Why a texture could not be created.

use std::error::Error;
use std::fmt;

/// Why a texture could not be created.
///
/// Non-exhaustive: a 0.6.x patch may add a variant, so a `match` on it outside
/// this crate keeps a `_` arm. One naming every variant does not compile (stage
/// 173b, docs/decisions/173b-from-0-6-a-patch-keeps-the-api.md):
///
/// ```compile_fail
/// use fanalor_render::TextureError as E;
///
/// fn every(error: &E) -> u8 {
///     match error {
///         E::Decode(..)
///         | E::SizeMismatch { .. }
///         | E::Size { .. }
///         | E::LevelsMismatch { .. }
///         | E::Layers { .. } => 0,
///     }
/// }
/// ```
#[derive(Debug)]
#[non_exhaustive]
pub enum TextureError {
    /// The bytes were not a PNG or a JPEG, or were a corrupt one.
    Decode(image::ImageError),
    /// The pixel data does not match the stated dimensions.
    SizeMismatch {
        /// The number of bytes expected.
        expected: usize,
        /// The number of bytes given.
        actual: usize,
        /// The stated width, in pixels.
        width: u32,
        /// The stated height, in pixels.
        height: u32,
    },
    /// The image has no pixels, or a side over what may be decoded or the
    /// device may hold: refused before any pixel is allocated.
    Size {
        /// Its width, in pixels.
        width: u32,
        /// Its height, in pixels.
        height: u32,
        /// The longest side allowed, in pixels.
        max: u32,
    },
    /// Smaller levels, or the pixels they came from, handed to a texture of
    /// another size.
    LevelsMismatch {
        /// The size the levels were made for, in pixels.
        made_for: (u32, u32),
        /// The texture's size, in pixels.
        size: (u32, u32),
    },
    /// A texture of no layers, or of more than the device may hold.
    Layers {
        /// The layers asked for.
        layers: u32,
        /// The most allowed.
        max: u32,
    },
}

impl fmt::Display for TextureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Decode(e) => write!(f, "failed to decode image: {e}"),
            Self::SizeMismatch {
                expected,
                actual,
                width,
                height,
            } => write!(
                f,
                "pixel data is {actual} bytes but {width}x{height} RGBA needs {expected}"
            ),
            Self::Size { width, height, max } => write!(
                f,
                "a {width}x{height} image cannot be a texture: each side must be 1 to {max} pixels"
            ),
            Self::LevelsMismatch { made_for, size } => write!(
                f,
                "levels of a {}x{} image cannot go under one of {}x{}",
                made_for.0, made_for.1, size.0, size.1
            ),
            Self::Layers { layers, max } => write!(
                f,
                "a texture cannot have {layers} layers: it has 1 to {max}"
            ),
        }
    }
}

impl Error for TextureError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Decode(e) => Some(e),
            Self::SizeMismatch { .. }
            | Self::Size { .. }
            | Self::LevelsMismatch { .. }
            | Self::Layers { .. } => None,
        }
    }
}
