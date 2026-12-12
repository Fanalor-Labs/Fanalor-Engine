//! How many physical pixels a UI point is: the screen's scale factor, less
//! on a screen too small for the HUD.

use fanalor_render::glam::Vec2;

/// Shrinks the whole UI on a small screen, so a HUD authored for a window
/// keeps its proportions on a phone.
///
/// A point is the screen's scale factor in physical pixels (a CSS pixel on
/// the web, a logical pixel on a desktop). While the screen's shorter side,
/// in those points, is under [`shorter_side`](Self::shorter_side), every
/// point is made smaller by the same fraction, so that side is
/// `shorter_side` points long: the HUD is laid out, drawn, hit-tested and
/// its text rasterized as on a screen of that size, and comes out smaller —
/// but never under [`min`](Self::min) of the scale factor, past which text
/// stops being readable: a 14-point label at 0.38 is 5 CSS pixels tall. On
/// a bigger screen a point stays the scale factor, unless
/// [`grow`](Self::grow) asks for the UI to grow with it too.
///
/// Unity's `CanvasScaler` in "Scale With Screen Size" and Godot's
/// `canvas_items` stretch, by one length rather than a reference
/// resolution: the shorter side reads the same in landscape and portrait,
/// so one number serves a game played either way
/// (`docs/decisions/d155-a-small-screen-shrinks-the-ui-by-its-shorter.md`).
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UiScaling {
    /// Points the screen's shorter side needs before the UI is drawn at
    /// the scale factor. `0` turns the shrinking off; at most
    /// [`MAX_SHORTER_SIDE`](Self::MAX_SHORTER_SIDE).
    pub shorter_side: u32,
    /// The least a point is shrunk to, as a share of the scale factor:
    /// above 0 and at most 1. `0.5` by default — a phone's ~203-point
    /// letterboxed screen would shrink to 0.38, where 14-point text is 5
    /// CSS pixels tall; it stops at half, a 7-pixel line, and the HUD
    /// takes more of the screen instead. `1` never shrinks.
    pub min: f32,
    /// Whether a screen with a longer shorter side grows the UI too,
    /// past the scale factor. Off by default: a big monitor shows more
    /// of the world, not a bigger HUD.
    pub grow: bool,
}

impl UiScaling {
    /// The engine's default [`shorter_side`](Self::shorter_side): a
    /// 960 × 540 window or larger draws its HUD at the scale factor, as
    /// before; a phone's ~390-point landscape screen at about 0.72 of it,
    /// a ~203-point letterboxed one at about 0.38.
    pub const DEFAULT_SHORTER_SIDE: u32 = 540;

    /// The longest [`shorter_side`](Self::shorter_side) that means
    /// anything: 16 384 points, wider than any screen a GPU can draw to
    /// (`wgpu`'s largest 2D texture on a desktop).
    pub const MAX_SHORTER_SIDE: u32 = 16_384;

    /// The engine's default [`min`](Self::min): half the scale factor.
    pub const DEFAULT_MIN: f32 = 0.5;

    /// No shrinking, no growing: a point is the scale factor on every
    /// screen.
    pub const OFF: Self = Self {
        shorter_side: 0,
        min: Self::DEFAULT_MIN,
        grow: false,
    };

    /// Whether these are settings a project can mean, and why not: a
    /// [`shorter_side`](Self::shorter_side) past
    /// [`MAX_SHORTER_SIDE`](Self::MAX_SHORTER_SIDE), or a
    /// [`min`](Self::min) that is not a share above 0 and up to 1. What the
    /// render settings refuse a file by.
    pub fn check(&self) -> Result<(), String> {
        if self.shorter_side > Self::MAX_SHORTER_SIDE {
            return Err(format!(
                "ui_scaling shorter_side {}: 0 (off) or up to {} points",
                self.shorter_side,
                Self::MAX_SHORTER_SIDE
            ));
        }
        if !(self.min.is_finite() && self.min > 0.0 && self.min <= 1.0) {
            return Err(format!(
                "ui_scaling min {}: a share of the scale factor above 0 and up to 1",
                self.min
            ));
        }
        Ok(())
    }

    /// Physical pixels per point on a screen `pixels` across, at
    /// `scale_factor` physical pixels per logical one — what the UI is
    /// laid out in (the size over this), drawn and rasterized at, and what
    /// a cursor's pixels are divided by to hit it.
    ///
    /// A scale factor that is not a positive number is taken as `1`; a
    /// screen with no area, or not a number, is left at the scale factor;
    /// a [`min`](Self::min) [`check`](Self::check) refuses is taken as
    /// [`DEFAULT_MIN`](Self::DEFAULT_MIN).
    pub fn pixels_per_point(&self, pixels: Vec2, scale_factor: f32) -> f32 {
        let scale_factor = if scale_factor.is_finite() && scale_factor > 0.0 {
            scale_factor
        } else {
            1.0
        };
        let shorter = pixels.min_element() / scale_factor;
        if self.shorter_side == 0 || !pixels.is_finite() || shorter <= 0.0 {
            return scale_factor;
        }
        let min = if self.min.is_finite() && self.min > 0.0 && self.min <= 1.0 {
            self.min
        } else {
            Self::DEFAULT_MIN
        };
        let fit = shorter / self.shorter_side as f32;
        let fit = if self.grow { fit } else { fit.min(1.0) };
        scale_factor * fit.max(min)
    }
}

impl Default for UiScaling {
    fn default() -> Self {
        Self {
            shorter_side: Self::DEFAULT_SHORTER_SIDE,
            min: Self::DEFAULT_MIN,
            grow: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_big_screen_keeps_the_scale_factor() {
        let scaling = UiScaling::default();
        assert_eq!(scaling.pixels_per_point(Vec2::new(1280.0, 720.0), 1.0), 1.0);
        assert_eq!(
            scaling.pixels_per_point(Vec2::new(2560.0, 1440.0), 2.0),
            2.0
        );
        assert_eq!(scaling.pixels_per_point(Vec2::new(960.0, 540.0), 1.0), 1.0);
    }

    #[test]
    fn a_small_screen_is_laid_out_as_one_the_reference_long() {
        let scaling = UiScaling::default();
        // A phone's landscape screen, 700 × 390 CSS pixels at 3 device
        // pixels each.
        let pixels = Vec2::new(2100.0, 1170.0);
        let ppp = scaling.pixels_per_point(pixels, 3.0);
        assert!((ppp - 3.0 * 390.0 / 540.0).abs() < 1e-5, "{ppp}");
        let points = pixels / ppp;
        assert!((points.y - 540.0).abs() < 1e-3, "{points}");
        // Portrait: the shorter side is the width.
        let ppp = scaling.pixels_per_point(Vec2::new(390.0, 844.0), 1.0);
        assert!((ppp - 390.0 / 540.0).abs() < 1e-6, "{ppp}");
    }

    #[test]
    fn a_tiny_screen_stops_at_the_floor() {
        // A phone's letterboxed screen, 360 × 203 CSS pixels at 3 device
        // pixels each, would fit at 0.38: it stops at half.
        let pixels = Vec2::new(1080.0, 609.0);
        let ppp = UiScaling::default().pixels_per_point(pixels, 3.0);
        assert!((ppp - 1.5).abs() < 1e-6, "{ppp}");
        let floor = UiScaling {
            min: 0.25,
            ..UiScaling::default()
        };
        let ppp = floor.pixels_per_point(pixels, 3.0);
        assert!((ppp - 3.0 * 203.0 / 540.0).abs() < 1e-5, "{ppp}");
        let never = UiScaling {
            min: 1.0,
            ..UiScaling::default()
        };
        assert_eq!(never.pixels_per_point(pixels, 3.0), 3.0);
    }

    #[test]
    fn nonsense_is_refused_and_drawn_as_the_default_floor() {
        assert_eq!(UiScaling::default().check(), Ok(()));
        assert_eq!(UiScaling::OFF.check(), Ok(()));
        let long = UiScaling {
            shorter_side: 20_000,
            ..UiScaling::default()
        };
        let refused = long.check().expect_err("too long");
        assert!(
            refused.contains("20000") && refused.contains("16384"),
            "{refused}"
        );
        for min in [0.0, -1.0, 1.5, f32::NAN, f32::INFINITY] {
            let scaling = UiScaling {
                min,
                ..UiScaling::default()
            };
            let refused = scaling.check().expect_err("not a share");
            assert!(refused.contains("min"), "{refused}");
            let ppp = scaling.pixels_per_point(Vec2::new(360.0, 203.0), 1.0);
            assert_eq!(ppp, 0.5, "{min}: drawn at the default floor");
        }
    }

    #[test]
    fn grow_scales_a_big_screen_up_and_off_never_scales() {
        let grow = UiScaling {
            grow: true,
            ..UiScaling::default()
        };
        assert_eq!(grow.pixels_per_point(Vec2::new(1920.0, 1080.0), 1.0), 2.0);
        let off = UiScaling::OFF;
        assert_eq!(off.pixels_per_point(Vec2::new(360.0, 203.0), 1.5), 1.5);
    }

    #[test]
    fn a_broken_screen_or_scale_factor_falls_back() {
        let scaling = UiScaling::default();
        assert_eq!(scaling.pixels_per_point(Vec2::ZERO, 2.0), 2.0);
        assert_eq!(scaling.pixels_per_point(Vec2::new(f32::NAN, 1.0), 2.0), 2.0);
        assert_eq!(
            scaling.pixels_per_point(Vec2::new(1280.0, 720.0), f32::NAN),
            1.0
        );
        assert_eq!(
            scaling.pixels_per_point(Vec2::new(1280.0, 720.0), -1.0),
            1.0
        );
    }

    #[test]
    fn it_reads_from_ron_with_defaults() {
        let read: UiScaling = ron::from_str("(shorter_side: 360)").expect("reads");
        assert_eq!(
            read,
            UiScaling {
                shorter_side: 360,
                ..UiScaling::default()
            }
        );
        let read: UiScaling = ron::from_str("(min: 0.75)").expect("reads");
        assert_eq!(read.min, 0.75);
        let read: UiScaling = ron::from_str("()").expect("reads");
        assert_eq!(read, UiScaling::default());
    }
}
