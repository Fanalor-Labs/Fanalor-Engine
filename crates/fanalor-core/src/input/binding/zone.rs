//! Where on the screen a touch binding listens: the part a finger has to
//! go down in to drive it.
//!
//! Every zone is a rectangle in whole percent of the screen — the named
//! ones are halves and quarters, [`TouchZone::Area`] any other — so a zone
//! is the same part of a phone in either orientation and of a window at
//! any size, and two zones' sizes compare exactly ([`TouchZone::area`]),
//! which is what a finger's owner is chosen by (`input/touch/owner.rs`).

use fanalor_render::glam::Vec2;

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
    /// A rectangle in whole percent of the screen, from its top-left:
    /// `Area(left: 75, top: 55, width: 20, height: 35)` is an on-screen
    /// button near the bottom-right corner. Inside the screen and not
    /// empty — `width` and `height` above 0, `left + width` and `top +
    /// height` at most 100 — or a map file naming it is refused.
    Area {
        /// Its left edge, in percent of the screen's width.
        left: u8,
        /// Its top edge, in percent of the screen's height.
        top: u8,
        /// Its width, in percent of the screen's width.
        width: u8,
        /// Its height, in percent of the screen's height.
        height: u8,
    },
}

/// A zone's rectangle in whole percent: left, top, width, height.
type Percent = (u16, u16, u16, u16);

impl TouchZone {
    /// Its rectangle in whole percent of the screen: left, top, width,
    /// height. Wide, so an `Area` past the screen adds up without
    /// wrapping.
    fn percent(self) -> Percent {
        match self {
            Self::Anywhere => (0, 0, 100, 100),
            Self::LeftHalf => (0, 0, 50, 100),
            Self::RightHalf => (50, 0, 50, 100),
            Self::BottomLeft => (0, 50, 50, 50),
            Self::BottomRight => (50, 50, 50, 50),
            Self::Area {
                left,
                top,
                width,
                height,
            } => (left.into(), top.into(), width.into(), height.into()),
        }
    }

    /// Whether it is a part of the screen at all: not empty, and inside
    /// it. Every named zone is; an `Area` may not be, and then holds no
    /// point.
    pub fn is_valid(self) -> bool {
        let (left, top, width, height) = self.percent();
        width > 0 && height > 0 && left + width <= 100 && top + height <= 100
    }

    /// How much of the screen it covers, in square percent: `10000` for
    /// [`Anywhere`](Self::Anywhere), `2500` for a quarter. Exact, so two
    /// zones of one size compare equal.
    pub fn area(self) -> u32 {
        let (_, _, width, height) = self.percent();
        u32::from(width) * u32::from(height)
    }

    /// Whether `point`, in pixels from the top-left of a `screen`, is in it.
    /// Its left and top edges are in, its right and bottom ones the next
    /// zone's — but an edge on the screen's edge reaches past it, so a
    /// finger a platform reports a pixel off the screen is still in the
    /// half it touched. A screen of no size has no zones.
    pub fn contains(self, point: Vec2, screen: Vec2) -> bool {
        share(point, screen).is_some_and(|at| self.contains_share(at))
    }

    /// Whether `at`, a share of the screen from its top-left (`0` to `1`
    /// on it), is in it.
    pub(crate) fn contains_share(self, at: Vec2) -> bool {
        let (left, top, width, height) = self.percent();
        let within = |at: f32, from: u16, size: u16| {
            let percent = at * 100.0;
            let to = from + size;
            (from == 0 || percent >= f32::from(from)) && (to >= 100 || percent < f32::from(to))
        };
        self.is_valid() && within(at.x, left, width) && within(at.y, top, height)
    }

    /// Its middle, on a `screen`: where a simulated finger goes down.
    pub fn centre(self, screen: Vec2) -> Vec2 {
        let (left, top, width, height) = self.percent();
        let middle = |from: u16, size: u16| (f32::from(from) + f32::from(size) * 0.5) / 100.0;
        screen * Vec2::new(middle(left, width), middle(top, height))
    }
}

/// `point`, in pixels of a `screen`, as a share of it: `None` on a screen
/// of no size or for a point that is not a number.
pub(crate) fn share(point: Vec2, screen: Vec2) -> Option<Vec2> {
    let at = point / screen;
    (screen.cmpgt(Vec2::ZERO).all() && at.is_finite()).then_some(at)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Vec2 = Vec2::new(1200.0, 600.0);

    #[test]
    fn the_named_zones_are_the_halves_and_quarters_they_were() {
        // As stage 86 had them: left is x below half, bottom is y at half
        // or below, and the screen's own edges reach past it.
        for (point, zones) in [
            (Vec2::new(599.0, 299.0), [true, true, false, false, false]),
            (Vec2::new(600.0, 300.0), [true, false, true, false, true]),
            (Vec2::new(-5.0, 700.0), [true, true, false, true, false]),
            (Vec2::new(1300.0, -5.0), [true, false, true, false, false]),
        ] {
            let found = [
                TouchZone::Anywhere,
                TouchZone::LeftHalf,
                TouchZone::RightHalf,
                TouchZone::BottomLeft,
                TouchZone::BottomRight,
            ]
            .map(|zone| zone.contains(point, SCREEN));
            assert_eq!(found, zones, "{point}");
        }
        assert_eq!(
            TouchZone::BottomRight.centre(SCREEN),
            Vec2::new(900.0, 450.0)
        );
        assert_eq!(TouchZone::LeftHalf.area(), 5000);
        assert_eq!(TouchZone::BottomLeft.area(), 2500);
    }

    #[test]
    fn an_area_is_a_rectangle_in_whole_percent() {
        let jump = TouchZone::Area {
            left: 75,
            top: 55,
            width: 20,
            height: 35,
        };
        assert!(jump.is_valid());
        assert_eq!(jump.area(), 700);
        // 900..1140 × 330..540 pixels.
        assert!(jump.contains(Vec2::new(900.0, 330.0), SCREEN));
        assert!(jump.contains(Vec2::new(1139.0, 539.0), SCREEN));
        assert!(
            !jump.contains(Vec2::new(1140.0, 400.0), SCREEN),
            "right edge"
        );
        assert!(!jump.contains(Vec2::new(899.0, 400.0), SCREEN));
        assert!(
            !jump.contains(Vec2::new(1000.0, 540.0), SCREEN),
            "bottom edge"
        );
        assert_eq!(jump.centre(SCREEN), Vec2::new(1020.0, 435.0));
    }

    #[test]
    fn an_empty_area_or_one_past_the_screen_is_not_valid_and_holds_nothing() {
        let area = |left, top, width, height| TouchZone::Area {
            left,
            top,
            width,
            height,
        };
        for bad in [
            area(10, 10, 0, 10),
            area(10, 10, 10, 0),
            area(60, 0, 41, 100),
            area(0, 90, 10, 11),
            area(255, 255, 255, 255),
        ] {
            assert!(!bad.is_valid(), "{bad:?}");
            assert!(!bad.contains(bad.centre(SCREEN), SCREEN), "{bad:?}");
        }
        assert!(area(0, 0, 100, 100).is_valid());
    }

    #[test]
    fn a_screen_of_no_size_has_no_zones() {
        for screen in [Vec2::ZERO, Vec2::new(1200.0, 0.0)] {
            assert!(!TouchZone::Anywhere.contains(Vec2::ZERO, screen));
        }
        assert!(!TouchZone::Anywhere.contains(Vec2::NAN, SCREEN));
    }
}
