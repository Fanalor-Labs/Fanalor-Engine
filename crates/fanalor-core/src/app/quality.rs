//! The graphics' quality, from the tick that sets it to the frame drawn by
//! it.

use super::App;
use crate::graphics::Graphics;

impl App {
    /// The quality 3D is drawn at, as [`Tick::graphics`](crate::Tick::graphics)
    /// has it: for a tool or a test to set from outside a tick, taken by the
    /// next frame.
    pub fn graphics_mut(&mut self) -> &mut Graphics {
        &mut self.graphics
    }

    /// Takes the quality the frame's ticks left as the one all of it is
    /// drawn at, whatever changes it while it is.
    pub(super) fn take_quality(&mut self) {
        let quality = self.graphics.quality();
        self.world3d.quality = quality;
        self.hold_decals(quality);
    }
}

#[cfg(test)]
mod tests;
