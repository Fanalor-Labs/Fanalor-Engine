//! What an active ragdoll holds: the joints its parts drive, which 3D IK
//! leaves alone, and its owner's clip players, whose events do not fire.

use std::collections::HashSet;

use fanalor_ecs::{Entity, World};

use super::{Ragdoll3D, RagdollPart3D};
use crate::hierarchy::{parent_of, MAX_DEPTH};
use crate::ik3d::turn::path_root;
use crate::keyframes::FiredEvents;

/// Every joint a ragdoll part drives now.
pub fn driven_joints(world: &World) -> HashSet<Entity> {
    world
        .query::<RagdollPart3D>()
        .map(|(_, part)| part.joint)
        .collect()
}

/// Every entity whose ragdoll has parts now.
pub fn active_owners(world: &World) -> HashSet<Entity> {
    world
        .query::<RagdollPart3D>()
        .map(|(_, part)| part.owner)
        .collect()
}

/// Whether `entity` is one of `owners` or under one.
pub fn is_held(world: &World, owners: &HashSet<Entity>, entity: Entity) -> bool {
    let mut at = entity;
    for _ in 0..=MAX_DEPTH {
        if owners.contains(&at) {
            return true;
        }
        match parent_of(world, at) {
            Some(parent) => at = parent,
            None => return false,
        }
    }
    false
}

/// Where each active ragdoll's bones' paths start — its owner, or the
/// ancestor `root` parents up: the model whose players pose its joints.
pub fn active_roots(world: &World) -> HashSet<Entity> {
    active_owners(world)
        .into_iter()
        .map(|owner| {
            world
                .get::<Ragdoll3D>(owner)
                .and_then(|ragdoll| path_root(world, owner, ragdoll.root))
                .unwrap_or(owner)
        })
        .collect()
}

/// Takes out of `fired` every event, and its sound, of a player on an
/// active ragdoll's root ([`active_roots`]) or under it: a body falling
/// does not say its footsteps (175's events, muted while the clips still
/// run beneath).
pub fn quiet(world: &World, fired: &mut FiredEvents) {
    if fired.is_empty() || world.component_count::<RagdollPart3D>() == 0 {
        return;
    }
    let owners = active_roots(world);
    fired
        .events
        .retain(|event| !is_held(world, &owners, event.player));
    fired
        .sounds
        .retain(|sound| !is_held(world, &owners, sound.player));
}
