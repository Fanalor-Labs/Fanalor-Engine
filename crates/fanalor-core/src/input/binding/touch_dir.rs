//! What a touch binding reads of its finger, and how far a virtual stick's
//! finger slides to push it fully.

use fanalor_render::glam::Vec2;

/// What a touch binding reads of its finger: held at all, or dragged one
/// way from where it went down.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum TouchDir {
    /// Held, wherever the finger is.
    Hold,
    /// Dragged left of where it went down.
    Left,
    /// Dragged right of where it went down.
    Right,
    /// Dragged up from where it went down.
    Up,
    /// Dragged down from where it went down.
    Down,
}

impl TouchDir {
    /// How far an `offset` from where the finger went down — screen
    /// pixels, y down — lies this way, as a share of `radius`: `0` to `1`.
    /// `Hold` is `1` for any finger.
    pub fn amount(self, offset: fanalor_render::glam::Vec2, radius: f32) -> f32 {
        let along = match self {
            Self::Hold => return 1.0,
            Self::Left => -offset.x,
            Self::Right => offset.x,
            Self::Up => -offset.y,
            Self::Down => offset.y,
        };
        if radius > 0.0 {
            (along / radius).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }
}

/// How far a virtual stick's finger slides to push it fully, in pixels: a
/// twelfth of the screen's shorter side, or 60 before the size is known.
pub(crate) fn stick_radius(screen: Vec2) -> f32 {
    let side = screen.x.min(screen.y);
    if side > 0.0 {
        side / 12.0
    } else {
        60.0
    }
}
