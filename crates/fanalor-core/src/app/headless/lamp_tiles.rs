//! What a headless run's point and spot lights cost in shadow: how many of
//! their tiles its screenshots drew, for a test or a benchmark to read.

use super::Headless;

impl Headless {
    /// How many tiles of the point and spot lights' shadows its screenshots
    /// have drawn (`Renderer::lamp_tiles_drawn_3d`): a tile is drawn only
    /// when what it would hold changed, so two screenshots of a still scene
    /// add none for the second. 0 before the first.
    pub fn lamp_tiles_drawn(&self) -> u64 {
        self.app
            .renderer
            .as_ref()
            .map_or(0, fanalor_render::Renderer::lamp_tiles_drawn_3d)
    }

    /// How many layers the 3D shadow map has — one a cascade, two at least,
    /// and one more where point and spot lights cast; `None` when nothing
    /// has cast a shadow lately, and no map is held.
    pub fn shadow_map_layers(&self) -> Option<usize> {
        let map = self.app.renderer.as_ref()?.shadow_map_3d()?;
        Some(map.layers())
    }
}
