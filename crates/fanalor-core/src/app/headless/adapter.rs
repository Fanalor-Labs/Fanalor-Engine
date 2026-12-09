//! The GPU a headless run draws with, for a report to name and a test to
//! reach.

use super::Headless;

impl Headless {
    /// The adapter the screenshots are drawn with — its name, backend,
    /// driver and driver version — or `None` before the first screenshot
    /// has made the device. What a failed GPU test prints, so a report
    /// says which driver drew the frame (stage 164).
    pub fn adapter(&self) -> Option<fanalor_render::wgpu::AdapterInfo> {
        self.app
            .renderer
            .as_ref()
            .map(|renderer| renderer.context().device().adapter_info())
    }

    /// The device the screenshots are drawn with — whether it was lost
    /// ([`GpuContext::is_lost`](fanalor_render::GpuContext::is_lost)), its
    /// errors — or `None` before the first screenshot has made it.
    pub fn gpu(&self) -> Option<&fanalor_render::GpuContext> {
        self.app
            .renderer
            .as_ref()
            .map(fanalor_render::Renderer::context)
    }
}
