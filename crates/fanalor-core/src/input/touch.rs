//! Fingers on the screen: where each went down, where it is and was when
//! the frame began, whether it went down or up this frame, and the bound
//! zones it belongs to (`touch/owner.rs`), or whether the UI took it
//! (`touch/pointer.rs`).

use std::collections::BTreeSet;

use fanalor_render::glam::Vec2;

use super::binding::has_size;
use super::TouchZone;

mod owner;
mod pointer;

use owner::Owner;
pub(crate) use pointer::TakenBy;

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
    /// frame ([`Touch::moved`]). Carried along with `start` when the
    /// finger's first report after a resize re-places it, so the screen
    /// changing under it is no move.
    pub previous: Vec2,
    /// It went down this frame.
    pub began: bool,
    /// It lifted, or the platform cancelled it, this frame. Kept until the
    /// frame ends, so a tap inside one frame is still seen.
    pub ended: bool,
    /// The bound zones it belongs to; `None` until actions are derived on a
    /// screen of some size after it went down.
    owner: Option<Owner>,
    /// It was taken away rather than lifted: the platform cancelled it,
    /// the window lost the focus, or its id came down again with no lift
    /// seen. Its end then clicks nothing (`app/pointer3d.rs`).
    cancelled: bool,
    /// What of the UI it went down on, if on any: no zone is then given
    /// it, or only a button's (`touch/pointer.rs`).
    ui: Option<TakenBy>,
    /// The screen changed size since it last moved: its next report is
    /// where the same finger is on the new screen, and places it rather
    /// than moves it.
    resized: bool,
}

impl Touch {
    /// Whether it ended taken away rather than lifted: cancelled by the
    /// platform, by the window losing the focus, or by its id coming down
    /// again with no lift seen.
    pub(crate) fn was_cancelled(&self) -> bool {
        self.cancelled
    }

    /// How far it moved this frame, in pixels: `position - previous`.
    pub fn moved(&self) -> Vec2 {
        self.position - self.previous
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
    /// The zones the map bound when owners were last chosen: the ones
    /// ownership decides among.
    bound: Vec<TouchZone>,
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
                    stale.cancelled = true;
                }
                self.list.push(Touch {
                    id,
                    start: position,
                    position,
                    previous: position,
                    began: true,
                    ended: false,
                    cancelled: false,
                    owner: None,
                    ui: None,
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
            (TouchPhase::Cancelled, Some(touch)) => {
                touch.ended = true;
                touch.cancelled = true;
            }
            // A move or an end for a finger never seen down: the window got
            // focus mid-touch. Nothing to follow.
            _ => {}
        }
    }

    pub(super) fn list(&self) -> &[Touch] {
        &self.list
    }

    /// The fingers `zone`'s bindings read, lifted ones included. Among the
    /// zones the map binds, those the zone owns — it went down in it and in
    /// nothing bound and smaller (`touch/owner.rs`); for a zone the map does
    /// not bind, every finger that went down in it. Before its owner is
    /// chosen, a finger is read by where it went down on `screen`.
    pub(super) fn in_zone(&self, zone: TouchZone, screen: Vec2) -> impl Iterator<Item = &Touch> {
        let bound = self.bound.contains(&zone);
        self.list.iter().filter(move |touch| match touch.owner {
            Some(owner) if bound => owner.holds(zone),
            Some(owner) => owner.went_down_in(zone),
            None => zone.contains(touch.start, screen),
        })
    }

    /// Keeps `bound`, the zones the map binds, and chooses the owner of
    /// every finger that has none yet among them, where it went down on
    /// `screen` — none for a finger the UI took, but that one down off a
    /// text field typed in is heard by the smallest zone it is in where
    /// that is one of `buttons`. A screen of no size has no zones: those
    /// fingers wait for one.
    pub(super) fn choose_owners(
        &mut self,
        bound: impl Iterator<Item = TouchZone>,
        buttons: &BTreeSet<TouchZone>,
        screen: Vec2,
    ) {
        self.bound.clear();
        self.bound.extend(bound);
        self.bound.sort_unstable();
        self.bound.dedup();
        if !has_size(screen) {
            return;
        }
        for touch in self.list.iter_mut().filter(|t| t.owner.is_none()) {
            let bound = self.bound.iter().copied();
            let owner = Owner::choose(touch.start, screen, bound);
            let has_it = match touch.ui {
                None => true,
                // It went down on top of them.
                Some(TakenBy::Control) => false,
                Some(TakenBy::Typing) => buttons.iter().any(|&zone| owner.holds(zone)),
            };
            touch.owner = Some(if has_it {
                owner
            } else {
                Owner::choose(touch.start, screen, std::iter::empty())
            });
        }
    }

    /// Puts the finger `id` down at `start` and slid to `position` — or,
    /// already down, there now — with no move this frame, owned by `zone`
    /// whatever else is bound: a finger a tool holds down to drive that
    /// zone's binding, placed on the screen as it is each time it is held.
    pub(super) fn place(
        &mut self,
        id: u64,
        zone: TouchZone,
        start: Vec2,
        position: Vec2,
        screen: Vec2,
    ) {
        let index = match self.list.iter().position(|t| t.id == id && !t.ended) {
            Some(index) => index,
            None => {
                self.on_touch(id, TouchPhase::Started, start);
                self.list.len() - 1
            }
        };
        let finger = &mut self.list[index];
        finger.start = start;
        finger.position = position;
        finger.previous = position;
        finger.resized = false;
        if has_size(screen) {
            finger.owner = Some(Owner::given(start, screen, zone));
            finger.ui = None;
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
            touch.cancelled = true;
        }
    }
}

#[cfg(test)]
mod input_tests;
#[cfg(test)]
mod tests;
