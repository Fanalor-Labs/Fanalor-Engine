//! Device, queue and swapchain ownership.

use crate::frame_buffers::FrameBuffers;

mod adapter;
#[cfg(target_os = "android")]
mod android;
mod create;
mod errors;
mod formats;
mod init_error;
#[cfg(not(target_arch = "wasm32"))]
mod live;
mod lost;
mod poll;
#[cfg(not(target_arch = "wasm32"))]
mod window_surface;

use adapter::present_mode;
pub use formats::TargetSupport;
pub use init_error::GpuInitError;
#[cfg(not(target_arch = "wasm32"))]
pub use live::LiveResources;
pub use lost::DeviceLoss;
pub use poll::PollError;

/// Owns the GPU device and, for a window, the swapchain surface.
///
/// Without a surface — [`GpuContext::headless`] — the configuration still
/// carries the format and size a window's would, so everything built from
/// it is built the same; there is just nothing to acquire or present.
pub struct GpuContext {
    surface: Option<wgpu::Surface<'static>>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    /// What a window's surface is made from, to make it again; `None`
    /// without a window. A page never loses its canvas.
    #[cfg(not(target_arch = "wasm32"))]
    origin: Option<window_surface::Origin>,
    /// What the device was asked of, to count what is alive on it. A page's
    /// browser does not say.
    #[cfg(not(target_arch = "wasm32"))]
    instance: wgpu::Instance,
    /// The format frames are drawn in: the surface's own when it is sRGB,
    /// else its sRGB view — see [`srgb_format`].
    format: wgpu::TextureFormat,
    /// What the adapter can do below full WebGPU: whether compute and
    /// vertex-stage storage, which GPU particles need, are there.
    downlevel: wgpu::DownlevelFlags,
    /// Buffers made for the frame being recorded; see [`FrameBuffers`].
    frame_buffers: FrameBuffers,
    /// What the 3D shot's targets may be: see [`TargetSupport`].
    targets: TargetSupport,
    /// The GPU errors no scope caught: see [`errors`].
    errors: std::sync::Arc<errors::UncapturedErrors>,
    /// Whether the device was lost: see [`lost`].
    lost: std::sync::Arc<lost::Lost>,
}

impl GpuContext {
    /// Whether there is a window to present to.
    pub fn has_surface(&self) -> bool {
        self.surface.is_some()
    }

    /// Lets go of the page's surface: for a lost device's context, kept
    /// until the one made after it is ready, so the canvas has one surface
    /// at a time. Nothing is acquired or presented afterwards.
    #[cfg(target_arch = "wasm32")]
    pub fn release_surface(&mut self) {
        self.surface = None;
    }

    /// The GPU device.
    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    /// The adapter's downlevel capability flags.
    pub fn downlevel(&self) -> wgpu::DownlevelFlags {
        self.downlevel
    }

    /// What the device can draw a 3D shot into: see [`TargetSupport`].
    pub fn target_support(&self) -> &TargetSupport {
        &self.targets
    }

    /// The queue commands are submitted to.
    pub fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }

    /// Where a pass makes a buffer that only this frame reads.
    pub fn frame_buffers(&self) -> &FrameBuffers {
        &self.frame_buffers
    }

    /// Submits `commands`, then destroys the frame's own buffers, which
    /// nothing recorded after this can use.
    pub fn submit(&self, commands: wgpu::CommandBuffer) {
        self.queue.submit(Some(commands));
        self.frame_buffers.retire();
    }

    /// The surface configuration: size, format and present mode.
    pub fn config(&self) -> &wgpu::SurfaceConfiguration {
        &self.config
    }

    /// The format everything drawn into the frame is drawn in, and so what
    /// every pipeline targeting it is built for. Always sRGB when the
    /// adapter allows it; not always `config().format`, which on the web is
    /// the canvas's linear format viewed as sRGB.
    pub fn format(&self) -> wgpu::TextureFormat {
        self.format
    }

    /// A view of an acquired frame in [`format`](Self::format).
    pub fn frame_view(&self, frame: &wgpu::SurfaceTexture) -> wgpu::TextureView {
        frame.texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(self.format),
            ..Default::default()
        })
    }

    /// Whether frames wait for the display's refresh: the surface's present
    /// mode. Off is wgpu's `AutoNoVsync` — immediate, else mailbox, else
    /// the vsync every surface has — so asking can never fail; it answers
    /// what was asked, not which of the three the driver gave. A browser
    /// paces frames itself whatever the mode.
    pub fn vsync(&self) -> bool {
        !matches!(
            self.config.present_mode,
            wgpu::PresentMode::AutoNoVsync
                | wgpu::PresentMode::Immediate
                | wgpu::PresentMode::Mailbox
        )
    }

    /// Turns vsync on or off by reconfiguring the surface with the matching
    /// present mode — see [`vsync`](Self::vsync). Asking for what it already
    /// is does nothing.
    pub fn set_vsync(&mut self, on: bool) {
        if self.vsync() == on {
            return;
        }
        self.config.present_mode = present_mode(on);
        self.reconfigure();
    }

    /// A zero-sized surface is invalid, so a minimised window is a no-op.
    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.reconfigure();
    }

    /// Applies the current configuration to the surface; does nothing without one.
    pub fn reconfigure(&mut self) {
        if let Some(surface) = &self.surface {
            surface.configure(&self.device, &self.config);
        }
    }

    /// Returns `None` when the frame should be skipped — always, without a
    /// surface. Recoverable states (`Outdated`, `Lost`) reconfigure the
    /// surface so the next call succeeds.
    pub fn acquire(&mut self) -> Option<wgpu::SurfaceTexture> {
        use wgpu::CurrentSurfaceTexture as Cst;

        let surface = self.surface.as_ref()?;
        match surface.get_current_texture() {
            Cst::Success(frame) => Some(frame),
            Cst::Suboptimal(frame) => {
                self.reconfigure();
                Some(frame)
            }
            Cst::Timeout | Cst::Occluded => None,
            Cst::Outdated | Cst::Lost => {
                self.reconfigure();
                None
            }
            other => {
                log::warn!("surface acquire failed: {other:?}");
                None
            }
        }
    }

    /// Presents a frame from [`Self::acquire`] to the window.
    pub fn present(&self, frame: wgpu::SurfaceTexture) {
        self.queue.present(frame);
    }
}
