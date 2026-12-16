//! A ragdoll switched off, or its owner gone: its parts despawned, and each
//! joint they drove given back the local transform it had before.

use fanalor_ecs::{Entity, World};

use super::RagdollPart3D;
use crate::transform3d::Transform3D;

/// Despawns every part whose owner `goes` says, putting back each joint it
/// drove as it was before the part first drove it — a clip that keys a
/// joint's rotation alone would otherwise leave the translation the body
/// last gave it. Answers how many parts went.
///
/// A joint despawned meanwhile is passed over; a part whose owner is gone
/// is released by asking about the owner, which `goes` can see is dead.
pub fn release(world: &mut World, goes: impl Fn(&World, Entity) -> bool) -> usize {
    let leaving: Vec<(Entity, RagdollPart3D)> = world
        .query::<RagdollPart3D>()
        .filter(|(_, part)| goes(world, part.owner))
        .map(|(entity, part)| (entity, *part))
        .collect();
    for (entity, part) in &leaving {
        world.despawn(*entity);
        if let Some(local) = world.get_mut::<Transform3D>(part.joint) {
            *local = part.local;
        }
    }
    leaving.len()
}
