//! A finger's drag, read by a look action as a rate in a stick's unit: the
//! touch screen's twin of the mouse's motion (`input/motion.rs`).
//!
//! A share of the screen's shorter side, so a drag reads alike on any
//! screen's pixels and alike across and along; per second, so one turn
//! line multiplied by the frame's seconds serves the stick, the mouse and
//! a finger at any frame rate. Read per frame, as the mouse's motion is.

use super::{Direction, Input, MouseAxis, TouchZone};

impl Input {
    /// A `TouchDrag` binding's value: how far each finger `zone` has moved
    /// this frame along `axis` and `direction`, as a share of the screen's
    /// shorter side, per second, times `scale` — the fastest finger's, `0`
    /// and up, uncapped. Y is read up, as a stick's. A finger that lifted
    /// this frame still counts what it moved before it lifted. A screen of
    /// no size, no frame time, or a scale that is not finite and above zero
    /// reads nothing.
    pub(crate) fn drag_value(
        &self,
        zone: TouchZone,
        axis: MouseAxis,
        direction: Direction,
        scale: f32,
    ) -> f32 {
        let screen = self.screen();
        let side = screen.min_element();
        if self.frame_seconds <= 0.0 || side <= 0.0 || !scale.is_finite() || scale <= 0.0 {
            return 0.0;
        }
        self.touches()
            .iter()
            .filter(|touch| touch.is_in(zone, screen))
            .map(|touch| {
                let moved = touch.moved();
                let along = match axis {
                    MouseAxis::X => moved.x,
                    MouseAxis::Y => -moved.y,
                };
                direction.part(along / side / self.frame_seconds * scale)
            })
            .fold(0.0, f32::max)
    }
}

#[cfg(test)]
mod tests;
