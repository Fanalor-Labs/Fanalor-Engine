//! A frame's UI panels drawn into their textures, before any shot shows
//! them: see [`world3d::UiPanels`](super::world3d::UiPanels).

use super::super::App;
use super::world3d::PanelSources;

impl App {
    /// Draws each UI panel whose UI changed into its texture, once the
    /// icons its texts name are loaded and before the frame's shots.
    /// Nothing without a renderer.
    pub(in crate::app) fn draw_ui_panels(&mut self) {
        let (Some(renderer), Some(textures), Some(atlases), Some(fonts)) = (
            self.renderer.as_mut(),
            self.textures.as_mut(),
            self.atlases.as_ref(),
            self.fonts.as_mut(),
        ) else {
            return;
        };
        self.world3d.panels.draw(
            &self.world,
            renderer,
            PanelSources {
                textures,
                atlases,
                fonts,
                controls: &self.ui_controls,
            },
        );
    }
}
