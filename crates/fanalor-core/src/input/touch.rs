//! Fingers on the screen: where each went down, where it is and was when
//! the frame began, whether it went down or up this frame, and the bound
//! zones it belongs to (`touch/owner.rs`).

use fanalor_render::glam::Vec2;

use super::binding::share;
use super::TouchZone;

mod owner;

use owner::Owner;

/// One finger, in physical pixels from the window's top-left: the game's
/// screen, standalone.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Touch {
    /// The platform's id for the finger, stable while it is down.
    pub id: u64,
    /// Where it went down.
    pub start: Vec2,
    /// Where it is now.
    pub position: Vec2,
    /// Where it was when the frame began — `start` for a finger that went
    /// down in it — so `position - previous` is how far it moved this
    /// frame ([`Touch::moved`]).
    pub previous: Vec2,
    /// It went down this frame.
    pub began: bool,
    /// It lifted, or the platform cancelled it, this frame. Kept until the
    /// frame ends, so a tap inside one frame is still seen.
    pub ended: bool,
    /// The bound zones it belongs to; `None` until actions are derived on a
    /// screen of some size after it went down.
    owner: Option<Owner>,
    /// The screen changed size since it last moved: its next report is
    /// where the same finger is on the new screen, and places it rather
    /// than moves it.
    resized: bool,
}

impl Touch {
    /// How far it moved this frame, in pixels: `position - previous`.
    pub fn moved(&self) -> Vec2 {
        self.position - self.previous
    }

    /// Whether `zone`'s bindings read this finger: it went down in the
    /// zone, and in no smaller zone the map binds. Before its owner is
    /// chosen, whether it went down in the zone on `screen`.
    pub(crate) fn is_in(&self, zone: TouchZone, screen: Vec2) -> bool {
        match self.owner {
            Some(owner) => owner.holds(zone),
            None => zone.contains(self.start, screen),
        }
    }

    /// Moves it to `position` — or, the first time after a resize, puts it
    /// there with its start and its frame's beginning carried along, so the
    /// screen changing under a finger is not a drag of it.
    fn go_to(&mut self, position: Vec2) {
        if self.resized {
            let shift = position - self.position;
            self.start += shift;
            self.previous += shift;
            self.resized = false;
        }
        self.position = position;
    }
}

/// What a platform said happened to a finger.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchPhase {
    /// A finger went down.
    Started,
    /// A finger moved.
    Moved,
    /// A finger lifted.
    Ended,
    /// The platform took a finger away without it lifting.
    Cancelled,
}

/// Every finger down this frame, and those that lifted in it.
#[derive(Debug, Clone, Default)]
pub(super) struct Touches {
    list: Vec<Touch>,
}

impl Touches {
    pub(super) fn on_touch(&mut self, id: u64, phase: TouchPhase, position: Vec2) {
        let found = self.list.iter_mut().find(|t| t.id == id && !t.ended);
        match (phase, found) {
            (TouchPhase::Started, found) => {
                // Down again without being seen to lift: the lift was lost.
                // Lifted now, rather than held for ever.
                if let Some(stale) = found {
                    stale.ended = true;
                }
                self.list.push(Touch {
                    id,
                    start: position,
                    position,
                    previous: position,
                    began: true,
                    ended: false,
                    owner: None,
                    resized: false,
                });
            }
            (TouchPhase::Moved, Some(touch)) => touch.go_to(position),
            (TouchPhase::Ended, Some(touch)) => {
                touch.go_to(position);
                touch.ended = true;
            }
            // Taken away where it last was: a cancel's own position is
            // not a move the finger made (a browser may report none).
            (TouchPhase::Cancelled, Some(touch)) => touch.ended = true,
            // A move or an end for a finger never seen down: the window got
            // focus mid-touch. Nothing to follow.
            _ => {}
        }
    }

    pub(super) fn list(&self) -> &[Touch] {
        &self.list
    }

    /// Chooses the owner of every finger that has none yet, among the
    /// `bound` zones, where it went down on `screen`. A screen of no size
    /// has no zones: those fingers wait for one.
    pub(super) fn choose_owners(
        &mut self,
        bound: impl Iterator<Item = TouchZone> + Clone,
        screen: Vec2,
    ) {
        for touch in self.list.iter_mut().filter(|t| t.owner.is_none()) {
            if let Some(at) = share(touch.start, screen) {
                touch.owner = Some(Owner::choose(at, bound.clone()));
            }
        }
    }

    /// Gives the finger `id` to `zone`, whatever else is bound: one a tool
    /// put down at the zone's middle to drive its binding.
    pub(super) fn give(&mut self, id: u64, zone: TouchZone, screen: Vec2) {
        let finger = self.list.iter_mut().find(|t| t.id == id && !t.ended);
        if let (Some(finger), Some(at)) = (finger, share(zone.centre(screen), screen)) {
            finger.owner = Some(Owner::given(at, zone));
        }
    }

    /// The screen changed size: what each finger moved so far this frame
    /// was on the old one, and its next report is on the new one.
    pub(super) fn on_resize(&mut self) {
        for touch in &mut self.list {
            touch.previous = touch.position;
            touch.resized = true;
        }
    }

    /// Lifted fingers go; the rest are no longer new, and start the next
    /// frame where they are.
    pub(super) fn end_frame(&mut self) {
        self.list.retain(|t| !t.ended);
        for touch in &mut self.list {
            touch.began = false;
            touch.previous = touch.position;
        }
    }

    /// Every finger lifts: the window lost focus.
    pub(super) fn release_all(&mut self) {
        for touch in &mut self.list {
            touch.ended = true;
        }
    }
}

#[cfg(test)]
mod input_tests;
#[cfg(test)]
mod tests;
