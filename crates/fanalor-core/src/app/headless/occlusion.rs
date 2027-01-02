//! What a headless run's ambient occlusion cost, for a test or a benchmark
//! to read.

use super::Headless;

impl Headless {
    /// How many of the shots its screenshots drew had ambient occlusion
    /// (`Renderer::occlusions_drawn_3d`): none while `default.render.ron`
    /// turns it off, nor before the first.
    pub fn occlusions_drawn(&self) -> u64 {
        let renderer = self.app.renderer.as_ref();
        renderer.map_or(0, fanalor_render::Renderer::occlusions_drawn_3d)
    }
}
