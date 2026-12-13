//! The game's multiplier on every UI point — a "HUD size" option — set
//! from a tick and taken by the loop's next frame.

use super::UiControls;

/// A multiplier [`UiControls::check_scale`] has taken: `1` by default.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Scale(f32);

impl Default for Scale {
    fn default() -> Self {
        Self(1.0)
    }
}

impl UiControls {
    /// The least [`set_scale`](Self::set_scale) takes: a quarter. On a
    /// small screen shrunk to the default floor that is an eighth of the
    /// scale factor, where 14-point text is under two pixels tall.
    pub const MIN_SCALE: f32 = 0.25;

    /// The most [`set_scale`](Self::set_scale) takes: four times. A
    /// 200-point panel is then 800 pixels on a desktop, past a 720-pixel
    /// window's height.
    pub const MAX_SCALE: f32 = 4.0;

    /// Whether `scale` is one [`set_scale`](Self::set_scale) takes, and
    /// why not: a number from [`MIN_SCALE`](Self::MIN_SCALE) to
    /// [`MAX_SCALE`](Self::MAX_SCALE).
    pub fn check_scale(scale: f32) -> Result<(), String> {
        if (Self::MIN_SCALE..=Self::MAX_SCALE).contains(&scale) {
            Ok(())
        } else {
            Err(format!(
                "ui scale {scale}: a multiplier from {} to {}",
                Self::MIN_SCALE,
                Self::MAX_SCALE
            ))
        }
    }

    /// Makes every UI point `scale` times as big, on top of what the
    /// project's `UiScaling` makes of the screen — a "HUD size" option: `2`
    /// draws the HUD twice as big, laid out on half as many points. The
    /// loop takes it from the next frame on, for the layout, the drawing,
    /// the text's raster size and the pointer's hit test alike, so a click
    /// lands on what is drawn under it. A value
    /// [`check_scale`](Self::check_scale) refuses is said and not taken:
    /// the scale stays what it was. A game that ends (the editor's Stop)
    /// takes its scale with it.
    pub fn set_scale(&mut self, scale: f32) {
        match Self::check_scale(scale) {
            Ok(()) => self.scale = Scale(scale),
            Err(why) => log::warn!("set_scale: {why}; keeping {}", self.scale.0),
        }
    }

    /// The game's multiplier on every UI point: `1` until
    /// [`set_scale`](Self::set_scale) changes it.
    pub fn scale(&self) -> f32 {
        self.scale.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scale_is_one_until_set_and_a_refused_one_keeps_the_last() {
        let mut controls = UiControls::default();
        assert_eq!(controls.scale(), 1.0);
        controls.set_scale(1.5);
        assert_eq!(controls.scale(), 1.5);
        for refused in [0.0, -1.0, 0.2, 4.5, f32::NAN, f32::INFINITY] {
            let why = UiControls::check_scale(refused).expect_err("refused");
            assert!(why.contains("0.25") && why.contains('4'), "{why}");
            controls.set_scale(refused);
            assert_eq!(controls.scale(), 1.5, "{refused}: kept");
        }
        for edge in [UiControls::MIN_SCALE, UiControls::MAX_SCALE] {
            controls.set_scale(edge);
            assert_eq!(controls.scale(), edge);
        }
    }
}
