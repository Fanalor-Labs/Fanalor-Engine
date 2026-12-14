//! Which bound zones a finger belongs to: the smallest it went down in,
//! for its life — so an on-screen button inside a look half presses
//! without also looking.
//!
//! Chosen once, against the zones the map binds and the screen as they
//! are the first time actions are derived after the finger went down
//! (`Input::update_actions`), and kept: the screen resized or turned while
//! the finger is down, or a map reloaded with a smaller zone under it,
//! change nothing about where it went down. Kept as the pixel it went down
//! at on the screen it went down on, and the owner's size in square
//! percent. Zones the same size are tied, and every one of them the finger
//! went down in has it: no hidden order decides between two parts of the
//! screen a map made alike — a zone of the owner's exact size bound later
//! over where it went down is such a tie, and shares it too.
//!
//! Ownership only decides among the zones the map binds. A zone it does
//! not bind — a raw read of `Touch(Anywhere, Hold)` for "tap to start" —
//! sees every finger that went down in it (`Touches::in_zone`).

use fanalor_render::glam::Vec2;

use crate::input::TouchZone;

/// The zones a finger belongs to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Owner {
    /// Where the finger went down, in pixels of `screen`.
    start: Vec2,
    /// The screen it went down on.
    screen: Vec2,
    /// The size of the smallest bound zone it went down in, in square
    /// percent; `None` when it went down in none.
    area: Option<u32>,
}

impl Owner {
    /// A finger down at `start` on `screen`, among the `bound` zones:
    /// owned by the smallest of them it is in.
    pub(crate) fn choose(
        start: Vec2,
        screen: Vec2,
        bound: impl Iterator<Item = TouchZone>,
    ) -> Self {
        let area = bound
            .filter(|zone| zone.contains(start, screen))
            .map(TouchZone::area)
            .min();
        Self {
            start,
            screen,
            area,
        }
    }

    /// A finger down at `start` on `screen` that `zone` owns, whatever
    /// else is bound: one a tool puts down to drive that zone's binding.
    pub(crate) fn given(start: Vec2, screen: Vec2, zone: TouchZone) -> Self {
        Self {
            start,
            screen,
            area: Some(zone.area()),
        }
    }

    /// Whether `zone`, bound, has the finger: it went down in it, and in
    /// nothing bound and smaller.
    pub(crate) fn holds(&self, zone: TouchZone) -> bool {
        self.area == Some(zone.area()) && self.went_down_in(zone)
    }

    /// Whether the finger went down in `zone`, owner or not.
    pub(crate) fn went_down_in(&self, zone: TouchZone) -> bool {
        zone.contains(self.start, self.screen)
    }

    /// Whether a bound zone has the finger: it went down in one. Kept for
    /// its life with the rest, so a map swapped under it changes nothing.
    pub(crate) fn is_a_zones(&self) -> bool {
        self.area.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Vec2 = Vec2::new(1000.0, 1000.0);

    const JUMP: TouchZone = TouchZone::Area {
        left: 75,
        top: 55,
        width: 20,
        height: 35,
    };

    fn at(x: f32, y: f32) -> Vec2 {
        Vec2::new(x, y) * SCREEN
    }

    #[test]
    fn the_smallest_zone_the_finger_went_down_in_has_it() {
        let bound = [TouchZone::RightHalf, JUMP, TouchZone::BottomLeft];
        let on_jump = Owner::choose(at(0.8, 0.7), SCREEN, bound.into_iter());
        assert!(on_jump.holds(JUMP));
        assert!(!on_jump.holds(TouchZone::RightHalf), "the look half");
        assert!(on_jump.went_down_in(TouchZone::RightHalf));
        let beside = Owner::choose(at(0.6, 0.7), SCREEN, bound.into_iter());
        assert!(beside.holds(TouchZone::RightHalf) && !beside.holds(JUMP));
    }

    #[test]
    fn zones_of_one_size_it_went_down_in_share_it() {
        let alike = TouchZone::Area {
            left: 50,
            top: 0,
            width: 50,
            height: 100,
        };
        let bound = [TouchZone::RightHalf, alike, TouchZone::BottomLeft];
        let owner = Owner::choose(at(0.7, 0.2), SCREEN, bound.into_iter());
        assert!(owner.holds(TouchZone::RightHalf) && owner.holds(alike));
        assert!(!owner.holds(TouchZone::BottomLeft), "same size, not in it");
    }

    #[test]
    fn a_finger_down_in_no_bound_zone_is_owned_by_none() {
        let owner = Owner::choose(at(0.2, 0.2), SCREEN, [TouchZone::BottomLeft].into_iter());
        assert!(!owner.holds(TouchZone::BottomLeft));
        assert!(!owner.holds(TouchZone::Anywhere));
        assert!(owner.went_down_in(TouchZone::Anywhere));
    }
}
