//! The screen the UI is laid out on this frame, in the points a tick lays
//! things out in.

use fanalor_render::glam::Vec2;

use super::UiControls;

/// What the loop last said of the screen: none yet by default.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Screen {
    points: Vec2,
    pixels_per_point: f32,
}

impl Default for Screen {
    fn default() -> Self {
        Self {
            points: Vec2::ZERO,
            pixels_per_point: 1.0,
        }
    }
}

impl UiControls {
    /// How big the screen is this frame, in UI points: what a
    /// [`UiRect`](crate::UiRect)'s anchors are shares of, in the unit of its
    /// offsets and of `tick.measure_text` — so a share of the screen and a
    /// text's width can be set against each other.
    ///
    /// Exactly the size the HUD is laid out on this frame: the physical
    /// pixels over [`pixels_per_point`](Self::pixels_per_point). It changes
    /// as the window is resized, moves to a display of another scale, or
    /// the HUD size changes, so ask for it rather than keep it; a
    /// [`set_scale`](Self::set_scale) is in it from the next frame on, as
    /// it is on the screen.
    ///
    /// In the editor it is the game view's while the game plays there, else
    /// the scene view's; never the window's, which `tick.input.screen()` may
    /// be: use this one rather than divide that. With no
    /// screen — a dedicated server, a `Headless` run given none — it is
    /// zero both ways, so check before dividing by it. A
    /// [`UiPanel3D`](crate::UiPanel3D) has points of its own, which this
    /// says nothing of.
    pub fn screen(&self) -> Vec2 {
        self.screen.points
    }

    /// How many physical pixels a UI point is this frame: the display's
    /// scale factor, shrunk on a small screen by the project's
    /// [`UiScaling`](crate::UiScaling), times [`scale`](Self::scale). What
    /// the input counts in pixels is in points divided by it:
    /// `tick.input.cursor_position() / tick.ui.pixels_per_point()`.
    /// Always above zero, with no screen too.
    pub fn pixels_per_point(&self) -> f32 {
        self.screen.pixels_per_point
    }

    /// The loop's, before each frame's controls and ticks: the screen this
    /// frame's UI is laid out on, `points` across at `pixels_per_point`.
    /// It moves nothing on the screen, only what
    /// [`screen`](Self::screen) and
    /// [`pixels_per_point`](Self::pixels_per_point) answer, so a game has
    /// no use for it.
    pub fn set_screen(&mut self, points: Vec2, pixels_per_point: f32) {
        self.screen = Screen {
            points,
            pixels_per_point,
        };
    }
}
