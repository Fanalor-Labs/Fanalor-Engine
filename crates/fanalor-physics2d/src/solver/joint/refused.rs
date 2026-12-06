//! A joint the step cannot solve as it is, and saying so once.
//!
//! A joint naming a body the world does not hold, the same body twice, an
//! end that is no body, a zero axis or a number that is not one joins
//! nothing — rather than holding to the world, or spreading a NaN to its
//! bodies — and is said once per joint entity, with the reason, as 3D's
//! refused bodies and joints are (`fanalor-physics3d`'s `usable.rs`).

use std::fmt;

use fanalor_ecs::hash::FastMap;
use fanalor_ecs::Entity;
use fanalor_scene::Joint2D;

/// Why a joint joins nothing this step.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Refused {
    /// It names a body the world does not hold.
    MissingBody,
    /// Its two ends are one body.
    SameBody,
    /// An end is not a body the step simulates: no `RigidBody2D` or
    /// collider on it.
    NotABody,
    /// Its kind's axis is zero or not finite.
    NoAxis,
    /// An anchor, or a body's transform, is not finite.
    Anchors,
    /// Its kind holds a rest, limit, length, reference angle or spring
    /// rate that is not a finite number.
    KindNotFinite,
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::MissingBody => "it names a body the world does not hold",
            Self::SameBody => "it names the same body as both its ends",
            Self::NotABody => {
                "an end is not a body the step simulates (no RigidBody2D or collider)"
            }
            Self::NoAxis => "its axis is zero or not a finite number",
            Self::Anchors => "an anchor or a body's transform is not a finite number",
            Self::KindNotFinite => {
                "a limit, spring, length or reference angle in its kind is not a finite number"
            }
        })
    }
}

/// What has been said about which joint, so each problem is said once —
/// and again only if it changes, or goes away and comes back.
#[derive(Debug, Default)]
pub struct JointWarnings {
    said: FastMap<Entity, Refused>,
    told: usize,
}

impl JointWarnings {
    /// Says `why` `owner`'s joint joins nothing, unless that was the last
    /// thing said about it.
    pub fn say(&mut self, owner: Entity, why: Refused) {
        if self.said.insert(owner, why) != Some(why) {
            self.told += 1;
            log::warn!("{owner:?}'s {} joins nothing: {why}", Joint2D::NAME);
        }
    }

    /// `owner`'s joint was solved this step: a later problem is news.
    pub fn clear(&mut self, owner: Entity) {
        self.said.remove(&owner);
    }

    /// Forgets the joints `keep` says are gone.
    pub fn retain(&mut self, mut keep: impl FnMut(Entity) -> bool) {
        if !self.said.is_empty() {
            self.said.retain(|&owner, _| keep(owner));
        }
    }

    /// Forgets everything.
    pub fn reset(&mut self) {
        self.said.clear();
    }

    /// What was last said about `owner`'s joint, while it still holds.
    pub fn about(&self, owner: Entity) -> Option<Refused> {
        self.said.get(&owner).copied()
    }

    /// How many warnings have been logged: one per problem, however many
    /// steps it lasts. For a test or a debug panel.
    pub fn told(&self) -> usize {
        self.told
    }
}
