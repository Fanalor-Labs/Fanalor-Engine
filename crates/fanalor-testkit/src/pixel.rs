//! A pixel read back from a texture, and the colour test scenes clear to.

use fanalor_render::wgpu;

/// One pixel read back from a texture, as 8-bit channels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rgba {
    /// Red.
    pub r: u8,
    /// Green.
    pub g: u8,
    /// Blue.
    pub b: u8,
    /// Alpha.
    pub a: u8,
}

impl Rgba {
    /// Whether this pixel is close enough to the test clear colour to be it.
    ///
    /// 0.1 linear encodes to roughly 89 in an sRGB texture, so the thresholds
    /// sit comfortably above that and well below anything the shaders emit.
    pub fn is_clear_ish(&self) -> bool {
        self.r < 120 && self.g < 120 && self.b < 130
    }
}

/// The colour the test scenes clear to, in linear values.
pub const CLEAR: wgpu::Color = wgpu::Color {
    r: 0.1,
    g: 0.1,
    b: 0.12,
    a: 1.0,
};
