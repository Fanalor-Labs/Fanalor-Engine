//! The GPU a headless run draws with, for a report to name.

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
}
