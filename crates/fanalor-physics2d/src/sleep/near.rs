//! Pairs at rest a hair apart, kept so a settled scene does not measure
//! them again every step.

use std::cell::Cell;

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec2;
use fanalor_scene::{Collider2D, Transform2D};

use super::Sleep;
use crate::hash::FastMap;
use crate::narrow::Contact2D;

/// A resting pair's last state, as [`Sleep::resting_pair`] keeps it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum RestingPair {
    /// Overlapping, with this contact.
    Contact(Contact2D),
    /// Near, with this normal.
    Near(Vec2),
}

impl Sleep {
    /// What a pair at rest — nothing in it awake — was the last time, for
    /// the collide to reuse instead of testing again: its contact, or the
    /// normal it was near with if neither side that cannot sleep has moved.
    /// `None` for a pair with something awake in it, or none kept.
    pub(crate) fn resting_pair(&self, world: &World, a: Entity, b: Entity) -> Option<RestingPair> {
        if self.is_awake_dynamic(world, a) || self.is_awake_dynamic(world, b) {
            return None;
        }
        if let Some(contact) = self.resting.get(&(a, b)) {
            return Some(RestingPair::Contact(*contact));
        }
        self.near
            .get(world, (a, b), |e| self.is_asleep(e))
            .map(RestingPair::Near)
    }

    /// Remembers a resting near pair, `normal` pushing `a` away from `b`, for
    /// the next step to reuse.
    pub(crate) fn remember_near(&mut self, world: &World, a: Entity, b: Entity, normal: Vec2) {
        let bodies = &self.bodies;
        let asleep = |e| bodies.get(&e).is_some_and(|body| body.asleep.is_some());
        self.near.remember(world, (a, b), normal, asleep);
    }

    /// Forgets every near pair not remembered since the last call: one that
    /// woke, moved apart or was despawned.
    pub(crate) fn keep_remembered_near(&mut self) {
        self.near.end_step();
    }
}

/// Every solid pair within the touching distance, not overlapping, with
/// nothing awake in it, and the normal it was found with.
///
/// The overlap cache (`Sleep::resting_pair`) trusts a sleeping pair not
/// to have moved, because a sleeper that moves wakes, and so does one whose
/// contact partner moves. A near pair is no body's contact partner — it must
/// not count as a sleeper's support — so a static or kinematic side moved
/// from outside the step would wake nothing: those sides' shapes are kept
/// and compared instead, and a pair whose fixed side changed is measured
/// again. A dynamic side needs no copy: the caller has checked it is asleep,
/// and a sleeper moved wakes.
#[derive(Debug, Clone, Default)]
pub(super) struct NearAtRest {
    pairs: FastMap<(Entity, Entity), Kept>,
    /// Counts steps, so a pair not seen this step can be told apart without
    /// a set of this step's pairs.
    step: u32,
}

#[derive(Debug, Clone, PartialEq)]
struct Kept {
    normal: Vec2,
    /// Each side's shape when it is not dynamic, `None` when it is asleep.
    fixed: [Option<(Collider2D, Transform2D)>; 2],
    /// The last step it was found still valid or remembered. A `Cell`
    /// because the finding happens in the collide, which only reads the
    /// sleep state, and marking it there spares remembering the pair again.
    seen: Cell<u32>,
}

impl NearAtRest {
    /// The normal `(a, b)` was near with, if it was and neither fixed side
    /// has changed since. The caller has checked nothing in it is awake, so
    /// each side is asleep — `asleep` says which — or not dynamic.
    pub(super) fn get(
        &self,
        world: &World,
        (a, b): (Entity, Entity),
        asleep: impl Fn(Entity) -> bool,
    ) -> Option<Vec2> {
        let kept = self.pairs.get(&(a, b))?;
        if kept.fixed != [fixed(world, a, &asleep), fixed(world, b, &asleep)] {
            return None;
        }
        kept.seen.set(self.step);
        Some(kept.normal)
    }

    /// Keeps `(a, b)`, near with `normal` and at rest this step — unless it
    /// is the pair [`get`](Self::get) found still valid this step, which
    /// has nothing new to keep.
    pub(super) fn remember(
        &mut self,
        world: &World,
        (a, b): (Entity, Entity),
        normal: Vec2,
        asleep: impl Fn(Entity) -> bool,
    ) {
        if self
            .pairs
            .get(&(a, b))
            .is_some_and(|kept| kept.seen.get() == self.step)
        {
            return;
        }
        let kept = Kept {
            normal,
            fixed: [fixed(world, a, &asleep), fixed(world, b, &asleep)],
            seen: Cell::new(self.step),
        };
        self.pairs.insert((a, b), kept);
    }

    /// Ends a step: forgets every pair neither found nor remembered in it —
    /// one that woke, moved apart or was despawned.
    pub(super) fn end_step(&mut self) {
        let step = self.step;
        self.pairs.retain(|_, kept| kept.seen.get() == step);
        self.step = self.step.wrapping_add(1);
    }

    /// Forgets every pair.
    pub(super) fn clear(&mut self) {
        self.pairs.clear();
    }
}

/// `entity`'s shape, unless it is a sleeping body — of a pair with nothing
/// awake in it, every side that is not asleep is not dynamic.
fn fixed(
    world: &World,
    entity: Entity,
    asleep: impl Fn(Entity) -> bool,
) -> Option<(Collider2D, Transform2D)> {
    if asleep(entity) {
        return None;
    }
    Some((
        *world.get::<Collider2D>(entity)?,
        *world.get::<Transform2D>(entity)?,
    ))
}
