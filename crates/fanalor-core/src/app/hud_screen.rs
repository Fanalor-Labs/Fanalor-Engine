//! The game's HUD screen for one frame: its size in physical pixels and
//! how many of them a UI point is — worked out once, as the frame sets the
//! game's screen (`set_game_screen`), and read by the controls' hit test
//! and by every draw of the HUD that frame, so a click lands on what is
//! drawn under it.

use fanalor_render::glam::Vec2;
use fanalor_scene::UiScaling;

/// A frame's HUD screen: `pixels` across, `scale` physical pixels a point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct HudScreen {
    pixels: Vec2,
    scale: f32,
}

impl HudScreen {
    /// A screen `pixels` across at `scale_factor` physical pixels a logical
    /// one, shrunk on a small screen by `scaling`
    /// ([`UiScaling::pixels_per_point`]). A size that is not a number, or
    /// negative, is no area.
    pub(crate) fn new(pixels: Vec2, scaling: &UiScaling, scale_factor: f32) -> Self {
        let pixels = if pixels.is_finite() {
            pixels.max(Vec2::ZERO)
        } else {
            Vec2::ZERO
        };
        Self {
            pixels,
            scale: scaling.pixels_per_point(pixels, scale_factor),
        }
    }

    /// Physical pixels a UI point: what the HUD is laid out, drawn and
    /// rasterized at and a cursor's pixels are divided by. Always a
    /// positive number.
    pub(crate) fn scale(&self) -> f32 {
        self.scale
    }

    /// The screen in points: what the HUD is laid out on.
    pub(crate) fn points(&self) -> Vec2 {
        self.pixels / self.scale
    }
}

impl Default for HudScreen {
    /// No screen yet: no area, one pixel a point.
    fn default() -> Self {
        Self {
            pixels: Vec2::ZERO,
            scale: 1.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_points_are_the_pixels_over_the_scale() {
        // A phone's 700 × 390 points at two pixels each.
        let hud = HudScreen::new(Vec2::new(1400.0, 780.0), &UiScaling::default(), 2.0);
        assert!((hud.scale() - 2.0 * 390.0 / 540.0).abs() < 1e-5);
        assert!((hud.points().y - 540.0).abs() < 1e-3, "{}", hud.points());
    }

    #[test]
    fn no_area_is_a_screen_of_none_at_the_scale_factor() {
        for pixels in [Vec2::ZERO, Vec2::new(-5.0, 10.0), Vec2::NAN] {
            let hud = HudScreen::new(pixels, &UiScaling::default(), 1.5);
            assert_eq!(hud.scale(), 1.5, "{pixels}");
            assert!(hud.points().is_finite(), "{pixels}: {}", hud.points());
        }
    }
}
