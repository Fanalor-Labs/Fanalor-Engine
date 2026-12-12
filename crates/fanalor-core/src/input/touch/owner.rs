//! Which bound zones a finger belongs to: the smallest it went down in,
//! for its life — so an on-screen button inside a look half presses
//! without also looking.
//!
//! Chosen once, against the zones the map binds and the screen as they
//! are the first time actions are derived after the finger went down
//! (`Input::update_actions`), and kept: a map reloaded, a zone added, the
//! screen resized or turned while the finger is down change nothing about
//! where it went down. Kept as a share of the screen and the owner's size
//! in square percent, both exact under a resize. Zones the same size are
//! tied, and every one of them the finger went down in has it: no hidden
//! order decides between two parts of the screen a map made alike.

use fanalor_render::glam::Vec2;

use crate::input::TouchZone;

/// The zones a finger belongs to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Owner {
    /// Where the finger went down, as a share of the screen it went down
    /// on.
    at: Vec2,
    /// The size of the smallest bound zone it went down in, in square
    /// percent; `None` when it went down in none.
    area: Option<u32>,
}

impl Owner {
    /// A finger down at `at`, a share of the screen, among the `bound`
    /// zones: owned by the smallest of them it is in.
    pub(crate) fn choose(at: Vec2, bound: impl Iterator<Item = TouchZone>) -> Self {
        let area = bound
            .filter(|zone| zone.contains_share(at))
            .map(TouchZone::area)
            .min();
        Self { at, area }
    }

    /// A finger down at `at` that `zone` owns, whatever else is bound: one
    /// a tool puts down to drive that zone's binding.
    pub(crate) fn given(at: Vec2, zone: TouchZone) -> Self {
        Self {
            at,
            area: Some(zone.area()),
        }
    }

    /// Whether `zone` has the finger: it went down in it, and nothing
    /// bound and smaller holds that point.
    pub(crate) fn holds(&self, zone: TouchZone) -> bool {
        self.area == Some(zone.area()) && zone.contains_share(self.at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const JUMP: TouchZone = TouchZone::Area {
        left: 75,
        top: 55,
        width: 20,
        height: 35,
    };

    #[test]
    fn the_smallest_zone_the_finger_went_down_in_has_it() {
        let bound = [TouchZone::RightHalf, JUMP, TouchZone::BottomLeft];
        let on_jump = Owner::choose(Vec2::new(0.8, 0.7), bound.into_iter());
        assert!(on_jump.holds(JUMP));
        assert!(!on_jump.holds(TouchZone::RightHalf), "the look half");
        let beside = Owner::choose(Vec2::new(0.6, 0.7), bound.into_iter());
        assert!(beside.holds(TouchZone::RightHalf) && !beside.holds(JUMP));
        // A zone not bound when it went down: smaller, but not its owner.
        assert!(!beside.holds(TouchZone::BottomRight));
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
        let owner = Owner::choose(Vec2::new(0.7, 0.2), bound.into_iter());
        assert!(owner.holds(TouchZone::RightHalf) && owner.holds(alike));
        assert!(!owner.holds(TouchZone::BottomLeft), "same size, not in it");
    }

    #[test]
    fn a_finger_down_in_no_bound_zone_drives_none() {
        let owner = Owner::choose(Vec2::new(0.2, 0.2), [TouchZone::BottomLeft].into_iter());
        assert!(!owner.holds(TouchZone::BottomLeft));
        assert!(!owner.holds(TouchZone::Anywhere));
    }
}
