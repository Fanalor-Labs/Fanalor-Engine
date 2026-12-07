//! A headless run's GPU pass timings: how long its screenshots took on the
//! GPU, pass by pass, for a benchmark to read.

use super::Headless;

impl Headless {
    /// Times each pass of the screenshots on the GPU from the next one on,
    /// or stops — the window's profiler timing (`Renderer::set_gpu_timing`)
    /// for a run with no window. Off until asked; kept across the first
    /// screenshot making the device. An adapter without timestamp queries
    /// times nothing ([`gpu_timing_supported`](Self::gpu_timing_supported)).
    pub fn set_gpu_timing(&mut self, on: bool) {
        self.gpu_timing = on;
        if let Some(renderer) = self.app.renderer.as_mut() {
            renderer.set_gpu_timing(on);
        }
    }

    /// Whether this run's adapter can time passes: `None` before the first
    /// screenshot has made the device.
    pub fn gpu_timing_supported(&self) -> Option<bool> {
        self.app
            .renderer
            .as_ref()
            .map(fanalor_render::Renderer::gpu_timing_supported)
    }

    /// The pass timings that have come back from the GPU since the last
    /// call, in milliseconds, by pass name — a screenshot's, once it has
    /// been read back, since reading it waits for the GPU. Empty with
    /// timing off, unsupported or no device yet.
    pub fn gpu_timings(&mut self) -> Vec<(&'static str, f64)> {
        self.app
            .renderer
            .as_mut()
            .map(fanalor_render::Renderer::gpu_timings)
            .unwrap_or_default()
    }
}
