//! The game's HUD screen for one frame: its size in physical pixels and
//! how many of them a UI point is — worked out once, as the frame sets the
//! game's screen (`set_game_screen`), and read by the controls' hit test
//! and by every draw of the HUD that frame, so a click lands on what is
//! drawn under it.

use fanalor_render::glam::Vec2;
use fanalor_scene::UiScaling;

/// A frame's HUD screen: `pixels` across, `scale` physical pixels a point,
/// `ui_scale` of them the game's multiplier.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct HudScreen {
    pixels: Vec2,
    scale: f32,
    ui_scale: f32,
}

impl HudScreen {
    /// A screen `pixels` across at `scale_factor` physical pixels a logical
    /// one, shrunk on a small screen by `scaling`
    /// ([`UiScaling::pixels_per_point`]), then times the game's `ui_scale`
    /// (`UiControls::scale`, its "HUD size"). A size that is not a number,
    /// or negative, is no area; a `ui_scale` `UiControls::check_scale`
    /// refuses — which `set_scale` never stores — is taken as one.
    pub(crate) fn new(pixels: Vec2, scaling: &UiScaling, scale_factor: f32, ui_scale: f32) -> Self {
        let pixels = if pixels.is_finite() {
            pixels.max(Vec2::ZERO)
        } else {
            Vec2::ZERO
        };
        let ui_scale = if fanalor_scene::UiControls::check_scale(ui_scale).is_ok() {
            ui_scale
        } else {
            1.0
        };
        Self {
            pixels,
            scale: scaling.pixels_per_point(pixels, scale_factor) * ui_scale,
            ui_scale,
        }
    }

    /// This frame's screen, or one `pixels` across laid out as this one
    /// would be — the same rule and multiplier, at one pixel a logical one:
    /// what a headless screenshot draws its HUD at, so a shot the size of
    /// the frame's screen draws exactly what was hit-tested.
    pub(crate) fn sized(&self, pixels: Vec2, scaling: &UiScaling) -> Self {
        if pixels == self.pixels {
            *self
        } else {
            Self::new(pixels, scaling, 1.0, self.ui_scale)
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
    /// No screen yet: no area, one pixel a point, no multiplier.
    fn default() -> Self {
        Self {
            pixels: Vec2::ZERO,
            scale: 1.0,
            ui_scale: 1.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_points_are_the_pixels_over_the_scale() {
        // A phone's 700 × 390 points at two pixels each.
        let hud = HudScreen::new(Vec2::new(1400.0, 780.0), &UiScaling::default(), 2.0, 1.0);
        assert!((hud.scale() - 2.0 * 390.0 / 540.0).abs() < 1e-5);
        assert!((hud.points().y - 540.0).abs() < 1e-3, "{}", hud.points());
    }

    #[test]
    fn no_area_is_a_screen_of_none_at_the_scale_factor() {
        for pixels in [Vec2::ZERO, Vec2::new(-5.0, 10.0), Vec2::NAN] {
            let hud = HudScreen::new(pixels, &UiScaling::default(), 1.5, 1.0);
            assert_eq!(hud.scale(), 1.5, "{pixels}");
            assert!(hud.points().is_finite(), "{pixels}: {}", hud.points());
        }
    }

    #[test]
    fn the_games_scale_multiplies_what_the_screen_makes_of_a_point() {
        // 1280 × 720 at one pixel a logical one is not shrunk: a HUD size
        // of 0.75 lays the HUD out on 1706.7 × 960 points, 1.5 on
        // 853.3 × 480.
        let desktop = Vec2::new(1280.0, 720.0);
        let small = HudScreen::new(desktop, &UiScaling::default(), 1.0, 0.75);
        assert_eq!(small.scale(), 0.75);
        assert!(
            (small.points() - Vec2::new(1706.667, 960.0))
                .abs()
                .max_element()
                < 1e-2
        );
        let big = HudScreen::new(desktop, &UiScaling::default(), 1.0, 1.5);
        assert_eq!(big.scale(), 1.5);
        assert!(
            (big.points() - Vec2::new(853.333, 480.0))
                .abs()
                .max_element()
                < 1e-2
        );
        // A phone's 700 × 390 points at two pixels each, shrunk to
        // 2 × 390 / 540, then 1.25 times that: 432 points tall.
        let phone = HudScreen::new(Vec2::new(1400.0, 780.0), &UiScaling::default(), 2.0, 1.25);
        assert!((phone.scale() - 1.25 * 2.0 * 390.0 / 540.0).abs() < 1e-5);
        assert!(
            (phone.points().y - 432.0).abs() < 1e-3,
            "{}",
            phone.points()
        );
        // A multiplier set_scale would refuse is one.
        for refused in [0.0, -2.0, 9.0, f32::NAN] {
            let hud = HudScreen::new(desktop, &UiScaling::default(), 1.0, refused);
            assert_eq!(hud.scale(), 1.0, "{refused}");
        }
    }

    #[test]
    fn a_shot_of_the_frames_size_is_the_frame_and_another_keeps_its_multiplier() {
        let scaling = UiScaling::default();
        let frame = HudScreen::new(Vec2::new(1280.0, 720.0), &scaling, 1.0, 1.5);
        assert_eq!(frame.sized(Vec2::new(1280.0, 720.0), &scaling), frame);
        // 700 × 390 shrinks to 390 / 540, times the frame's 1.5.
        let phone = frame.sized(Vec2::new(700.0, 390.0), &scaling);
        assert!((phone.scale() - 1.5 * 390.0 / 540.0).abs() < 1e-5);
    }
}
