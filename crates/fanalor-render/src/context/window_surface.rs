//! The window's surface, let go of and made again while the device stays.
//!
//! A phone takes a window's surface away when its app leaves the screen and
//! hands it another on the way back. The device, and every texture and
//! pipeline on it, outlives both: only the surface is made again.

use wgpu::SurfaceTarget;

use super::adapter::srgb_format;
use super::{GpuContext, GpuInitError};

/// What a surface is made from, kept beside the device it is for.
pub(super) struct Origin {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
}

impl GpuContext {
    /// Lets go of the window's surface: for a lost device's context, kept
    /// until the one made after it is ready, so the window has one surface
    /// at a time; and for a window whose surface the system takes back.
    /// Nothing is acquired or presented until
    /// [`restore_surface`](Self::restore_surface).
    pub fn release_surface(&mut self) {
        self.surface = None;
    }

    /// Makes the surface of `target` again, on this device, after
    /// [`release_surface`](Self::release_surface): what is drawn goes to it
    /// from the next frame, in the same format and with the same vsync.
    ///
    /// An error when the window has no surface to give, or gives one this
    /// device cannot draw what it drew before on; the context is then left
    /// without a surface, and a new device is the way on
    /// ([`GpuContext::try_new`]). A [`headless`](Self::headless) context
    /// has never had a window, and answers [`GpuInitError::Unsupported`].
    pub fn restore_surface(
        &mut self,
        target: impl Into<SurfaceTarget<'static>>,
        width: u32,
        height: u32,
    ) -> Result<(), GpuInitError> {
        // One window, one surface at a time.
        self.release_surface();
        let origin = self.origin.as_ref().ok_or(GpuInitError::Unsupported)?;
        let surface = origin
            .instance
            .create_surface(target)
            .map_err(|e| GpuInitError::Surface(e.to_string()))?;
        let mut config = surface
            .get_default_config(&origin.adapter, width.max(1), height.max(1))
            .ok_or(GpuInitError::Unsupported)?;
        let formats = surface.get_capabilities(&origin.adapter).formats;
        // Every pipeline is built for the first surface's format.
        if srgb_format(&formats, self.downlevel, &mut config) != self.format {
            return Err(GpuInitError::Unsupported);
        }
        config.present_mode = self.config.present_mode;
        surface.configure(&self.device, &config);
        self.config = config;
        self.surface = Some(surface);
        Ok(())
    }
}
