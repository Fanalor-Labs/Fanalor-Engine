//! A headless run's picture on the CPU: its pixels, read one at a time or
//! encoded as a PNG, and why one could not be taken.

use std::fmt;
use std::path::Path;

/// A drawn frame: tightly packed RGBA bytes, top row first, as a screen
/// shows them (sRGB).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Screenshot {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Pixels, four bytes each (red, green, blue, alpha), row by row, `width * height * 4` bytes.
    pub rgba: Vec<u8>,
}

impl Screenshot {
    /// The pixel at `x`, `y` from the top-left, or `None` off the image.
    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let i = ((y * self.width + x) * 4) as usize;
        self.rgba.get(i..i + 4).map(|p| [p[0], p[1], p[2], p[3]])
    }

    /// Writes it as a PNG at `path`.
    pub fn save_png(&self, path: &Path) -> Result<(), ScreenshotError> {
        image::save_buffer(
            path,
            &self.rgba,
            self.width,
            self.height,
            image::ColorType::Rgba8,
        )
        .map_err(|e| ScreenshotError::Write(e.to_string()))
    }

    /// The PNG's bytes, for a caller that sends rather than saves it.
    pub fn png_bytes(&self) -> Result<Vec<u8>, ScreenshotError> {
        let mut bytes = std::io::Cursor::new(Vec::new());
        image::write_buffer_with_format(
            &mut bytes,
            &self.rgba,
            self.width,
            self.height,
            image::ColorType::Rgba8,
            image::ImageFormat::Png,
        )
        .map_err(|e| ScreenshotError::Write(e.to_string()))?;
        Ok(bytes.into_inner())
    }
}

/// Why a screenshot could not be taken.
///
/// Non-exhaustive: a 0.6.x patch may add a variant, so a `match` on it outside
/// this crate keeps a `_` arm. One naming every variant does not compile (stage
/// 173b, docs/decisions/173b-from-0-6-a-patch-keeps-the-api.md):
///
/// ```compile_fail
/// use fanalor_core::ScreenshotError as E;
///
/// fn every(error: &E) -> u8 {
///     match error {
///         E::NoDevice | E::DeviceLost | E::Readback(..) | E::Write(..) => 0,
///     }
/// }
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ScreenshotError {
    /// No usable GPU adapter on this machine.
    NoDevice,
    /// The device was lost — a driver reset, a browser taking it back —
    /// and nothing was drawn. The call that notices the loss makes the
    /// device again, so a later one draws; a device lost on every try is
    /// left lost, and the run goes on without pictures.
    DeviceLost,
    /// The frame was drawn but never read back: the wait for the copy
    /// failed, or its buffer would not map. A device lost before the copy
    /// was waited for is [`DeviceLost`](Self::DeviceLost) instead.
    Readback(fanalor_render::ReadbackError),
    /// The PNG would not encode or write.
    Write(String),
}

impl fmt::Display for ScreenshotError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoDevice => write!(f, "no GPU adapter to draw with"),
            Self::DeviceLost => write!(f, "the GPU device was lost"),
            Self::Readback(e) => write!(f, "the frame could not be read back: {e}"),
            Self::Write(e) => write!(f, "could not write the screenshot: {e}"),
        }
    }
}

impl std::error::Error for ScreenshotError {}

impl From<fanalor_render::ReadbackError> for ScreenshotError {
    fn from(error: fanalor_render::ReadbackError) -> Self {
        match error {
            fanalor_render::ReadbackError::DeviceLost => Self::DeviceLost,
            error => Self::Readback(error),
        }
    }
}
