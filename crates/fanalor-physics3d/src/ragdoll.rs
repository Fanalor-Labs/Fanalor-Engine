//! A ragdoll's parts against what they belong to (stage 177a): a part
//! never touches its owner's character or colliders, and a character's
//! move never meets a part.
//!
//! The parts are spawned at the root where the joints are drawn — inside
//! the owner's capsule and its model's colliders — so a pair with them
//! would throw the body out of its own character on the first step. And a
//! ragdoll is cosmetic (docs/decisions/177a-a-ragdoll-is-bodies-at-the-root-its-bones-follow.md):
//! a server never spawns one, so a predicting client's character that
//! met a part would move where its server's did not. A part still lies on
//! the level, and another character's capsule — an obstacle to the bodies
//! the step moves — still shoves it aside.

use fanalor_ecs::hash::FastMap;
use fanalor_ecs::{Entity, World};
use fanalor_scene::hierarchy::{parent_of, MAX_DEPTH};
use fanalor_scene::{CharacterBody3D, RagdollPart3D, RigidBody3D};

use crate::colliders::Placed;

/// What each part of a world's ragdolls belongs to: its owner — the
/// entity whose `Ragdoll3D` spawned it — and the body nearest at or above
/// the owner, a character the model hangs under. A collider under the
/// owner, or one of that body's, is the part's own; anything else — a
/// floor under the same grouping root — is not.
pub(crate) struct Owners(FastMap<Entity, (Entity, Option<Entity>)>);

impl Owners {
    /// The parts of `world` and what they belong to; `None` in a world
    /// with no part, which is then looked at no further.
    pub(crate) fn of(world: &World) -> Option<Self> {
        if world.component_count::<RagdollPart3D>() == 0 {
            return None;
        }
        let owners: FastMap<Entity, (Entity, Option<Entity>)> = world
            .query::<RagdollPart3D>()
            .filter(|(_, part)| world.is_alive(part.owner))
            .map(|(entity, part)| (entity, (part.owner, body_at_or_above(world, part.owner))))
            .collect();
        (!owners.is_empty()).then_some(Self(owners))
    }

    /// Whether `other` belongs to the ragdoll `part` is a part of: a
    /// collider of its owner's body, or one at or under its owner.
    pub(crate) fn owns(&self, world: &World, part: &Placed, other: &Placed) -> bool {
        let Some(&(owner, body)) = self.0.get(&part.owner) else {
            return false;
        };
        Some(other.owner) == body || at_or_under(world, other.entity, owner)
    }

    /// Whether `a` and `b` are a part and something its ragdoll owns,
    /// either way round.
    pub(crate) fn apart(&self, world: &World, a: &Placed, b: &Placed) -> bool {
        self.owns(world, a, b) || self.owns(world, b, a)
    }
}

/// The nearest `RigidBody3D` or `CharacterBody3D` at or above `entity`.
fn body_at_or_above(world: &World, entity: Entity) -> Option<Entity> {
    let mut at = entity;
    for _ in 0..=MAX_DEPTH {
        if world.get::<RigidBody3D>(at).is_some() || world.get::<CharacterBody3D>(at).is_some() {
            return Some(at);
        }
        at = parent_of(world, at)?;
    }
    None
}

/// Whether `entity` is `ancestor` or under it.
fn at_or_under(world: &World, entity: Entity, ancestor: Entity) -> bool {
    let mut at = entity;
    for _ in 0..=MAX_DEPTH {
        if at == ancestor {
            return true;
        }
        match parent_of(world, at) {
            Some(parent) => at = parent,
            None => return false,
        }
    }
    false
}

/// Drops from `pairs` (indices into `placed`) every pair of a ragdoll's
/// part and what its ragdoll owns ([`Owners`]): the character the model
/// hangs under, the model's own colliders. Nothing is looked at in a world
/// with no part.
pub fn leave_out_owners(world: &World, pairs: &mut Vec<(usize, usize)>, placed: &[Placed]) {
    let Some(owners) = Owners::of(world) else {
        return;
    };
    pairs.retain(|&(i, j)| !owners.apart(world, &placed[i], &placed[j]));
}

/// Drops every part from what a character's cast may meet.
pub(crate) fn leave_out_parts(world: &World, candidates: &mut Vec<Placed>) {
    if world.component_count::<RagdollPart3D>() == 0 {
        return;
    }
    candidates.retain(|placed| world.get::<RagdollPart3D>(placed.owner).is_none());
}
