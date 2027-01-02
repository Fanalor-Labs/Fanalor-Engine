//! The graphics' quality a headless run is drawn at.

use super::Headless;
use crate::graphics::Graphics;

impl Headless {
    /// The quality 3D is drawn at, as the game's ticks left it.
    pub fn graphics(&self) -> &Graphics {
        &self.app.graphics
    }

    /// The same, to set from outside a tick: taken by the next frame
    /// stepped.
    pub fn graphics_mut(&mut self) -> &mut Graphics {
        &mut self.app.graphics
    }
}
