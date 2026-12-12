//! Where on the screen a touch binding listens: the part a finger has to
//! go down in to drive it.

/// The part of the screen a touch binding listens to: where a finger has
/// to go down to drive it. It may wander out after.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum TouchZone {
    /// Anywhere on the screen.
    Anywhere,
    /// The left half of the screen.
    LeftHalf,
    /// The right half of the screen.
    RightHalf,
    /// The left half of the bottom half: where a left thumb rests.
    BottomLeft,
    /// The right half of the bottom half: where a right thumb rests.
    BottomRight,
}

impl TouchZone {
    /// Whether `point`, in pixels from the top-left of a `screen`, is in it.
    pub fn contains(
        self,
        point: fanalor_render::glam::Vec2,
        screen: fanalor_render::glam::Vec2,
    ) -> bool {
        let (left, bottom) = (point.x < screen.x * 0.5, point.y >= screen.y * 0.5);
        match self {
            Self::Anywhere => true,
            Self::LeftHalf => left,
            Self::RightHalf => !left,
            Self::BottomLeft => left && bottom,
            Self::BottomRight => !left && bottom,
        }
    }

    /// Its middle, on a `screen`: where a simulated finger goes down.
    pub fn centre(self, screen: fanalor_render::glam::Vec2) -> fanalor_render::glam::Vec2 {
        let (x, y) = match self {
            Self::Anywhere => (0.5, 0.5),
            Self::LeftHalf => (0.25, 0.5),
            Self::RightHalf => (0.75, 0.5),
            Self::BottomLeft => (0.25, 0.75),
            Self::BottomRight => (0.75, 0.75),
        };
        screen * fanalor_render::glam::Vec2::new(x, y)
    }
}
