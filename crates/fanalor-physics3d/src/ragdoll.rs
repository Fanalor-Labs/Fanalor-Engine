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
use fanalor_scene::RagdollPart3D;

use crate::colliders::Placed;

/// The top of `entity`'s hierarchy: itself when it is a root.
fn top(world: &World, entity: Entity) -> Entity {
    let mut at = entity;
    for _ in 0..MAX_DEPTH {
        match parent_of(world, at) {
            Some(parent) => at = parent,
            None => break,
        }
    }
    at
}

/// Drops from `pairs` (indices into `placed`) every pair of a ragdoll's
/// part and a collider in its owner's hierarchy — the character the model
/// hangs under, the model's own colliders. Nothing is looked at in a world
/// with no part.
pub fn leave_out_owners(world: &World, pairs: &mut Vec<(usize, usize)>, placed: &[Placed]) {
    if world.component_count::<RagdollPart3D>() == 0 {
        return;
    }
    // Each part's body, and the top of its owner's hierarchy.
    let owners: FastMap<Entity, Entity> = world
        .query::<RagdollPart3D>()
        .filter(|(_, part)| world.is_alive(part.owner))
        .map(|(entity, part)| (entity, top(world, part.owner)))
        .collect();
    if owners.is_empty() {
        return;
    }
    let apart = |part: &Placed, other: &Placed| {
        owners
            .get(&part.owner)
            .is_some_and(|&owner| top(world, other.entity) == owner)
    };
    pairs.retain(|&(i, j)| {
        let (a, b) = (&placed[i], &placed[j]);
        !(apart(a, b) || apart(b, a))
    });
}

/// Drops every part from what a character's cast may meet.
pub(crate) fn leave_out_parts(world: &World, candidates: &mut Vec<Placed>) {
    if world.component_count::<RagdollPart3D>() == 0 {
        return;
    }
    candidates.retain(|placed| world.get::<RagdollPart3D>(placed.owner).is_none());
}
