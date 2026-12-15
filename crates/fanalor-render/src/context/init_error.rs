//! Why a device could not be made for a window.

use std::fmt;

/// What [`GpuContext::try_new`](super::GpuContext::try_new) answers when
/// there is no device to be had: the step that failed, in wgpu's words.
///
/// Non-exhaustive: a 0.6.x patch may add a variant, so a `match` on it outside
/// this crate keeps a `_` arm. One naming every variant does not compile (stage
/// 173b, docs/decisions/173b-from-0-6-a-patch-keeps-the-api.md):
///
/// ```compile_fail
/// use fanalor_render::GpuInitError as E;
///
/// fn every(error: &E) -> u8 {
///     match error {
///         E::Surface(..) | E::Adapter(..) | E::Device(..) | E::Unsupported => 0,
///     }
/// }
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum GpuInitError {
    /// The window's surface could not be made.
    Surface(String),
    /// No adapter can present to the surface.
    Adapter(String),
    /// The adapter refused the device.
    Device(String),
    /// The adapter cannot present to this surface at all.
    Unsupported,
}

impl fmt::Display for GpuInitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Surface(why) => write!(f, "failed to create surface: {why}"),
            Self::Adapter(why) => write!(f, "no compatible GPU adapter found: {why}"),
            Self::Device(why) => write!(f, "failed to request device: {why}"),
            Self::Unsupported => write!(f, "surface not supported by adapter"),
        }
    }
}

impl std::error::Error for GpuInitError {}
