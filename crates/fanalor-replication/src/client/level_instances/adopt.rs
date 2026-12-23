//! A replicated part a level instance's sync spawned, made the server's
//! entity rather than a second copy beside it.
//!
//! The server synced the same instance when it opened the level, so it
//! holds the part under `SceneId::derived(instance, record)`, and sends it
//! in a spawn of its own — which names no prefab: it is a part, not an
//! instance. The client's synced copy is the dressed one (its name, its
//! sprite, its place under the instance, the parts only it draws), so it
//! is the one kept. Under that id, the server's spawn adopts it when it
//! comes. When the server's copy came first — in the same snapshot, bare —
//! the sync could not have the id and took a fresh one: the synced copy
//! takes the id and the binding over, and the bare one goes. So does a
//! part the level brought that its prefab has made replicated since: the
//! server sends it under the level's id, which the client's copy holds.

use std::collections::HashMap;

use fanalor_ecs::{Entity, World};
use fanalor_scene::{hierarchy, ComponentRegistry, Parent, PrefabInstance, PrefabPart, SceneId};

use super::super::{spawn, Bound};
use crate::wire::NetId;

/// Binds each of `parts` — replicated entities of an instance a sync just
/// brought in step, bound to nothing, each with whether the sync spawned
/// it — to the server's entity it stands for, as above. `touched` is
/// everything the sync spawned or changed: what may name a part by the id
/// it is leaving.
///
/// A part the level brought, made replicated by its prefab since, is held
/// by the server under its own id; one the sync spawned, under the id the
/// sync derives. Either takes the binding of a server copy already here
/// under that id. With none, it stays for the server's spawn to adopt —
/// unless a spawned part could not have its id, held by something the
/// server does not send: then it would be a second copy, and goes.
pub(super) fn bind_replicated_parts(
    world: &mut World,
    registry: &ComponentRegistry,
    parts: &[(Entity, bool)],
    touched: &[Entity],
    bound: &mut HashMap<NetId, Bound>,
    by_entity: &mut HashMap<Entity, NetId>,
) {
    if parts.is_empty() {
        return;
    }
    // The server's copies here, by the id each came under.
    let mut sent: HashMap<SceneId, Entity> = by_entity
        .keys()
        .filter_map(|&entity| Some((*world.get::<SceneId>(entity)?, entity)))
        .collect();
    let mut renamed: HashMap<SceneId, SceneId> = HashMap::new();
    let mut rebound = false;
    for &(part, spawned) in parts {
        // Gone with a part above it.
        if !world.is_alive(part) {
            continue;
        }
        let Some(&now) = world.get::<SceneId>(part) else {
            continue;
        };
        let want = if spawned {
            match server_id(world, part) {
                Some(want) => want,
                None => continue,
            }
        } else {
            now
        };
        let server_copy = sent
            .get(&want)
            .copied()
            .filter(|&entity| entity != part && world.is_alive(entity));
        let Some(bare) = server_copy else {
            if now != want {
                log::warn!(
                    "a part a prefab sync added is held under its id by another entity; \
                     left out"
                );
                hierarchy::despawn_recursive(world, part);
            }
            // Otherwise the server's spawn finds it by that id.
            continue;
        };
        let Some(net) = by_entity.remove(&bare) else {
            continue;
        };
        by_entity.insert(part, net);
        if let Some(binding) = bound.get_mut(&net) {
            binding.entity = part;
            spawn::set_owner(world, part, binding.owner.map(|peer| peer.0));
        }
        // Not what hangs under it: that finds the kept copy by the id.
        world.despawn(bare);
        rebound = true;
        sent.insert(want, part);
        if now != want {
            world.insert(part, want);
            renamed.insert(now, want);
        }
    }
    if !rebound {
        return;
    }
    let links: Vec<(Entity, SceneId)> = world
        .query::<Parent>()
        .filter_map(|(entity, link)| renamed.get(&link.id).map(|&to| (entity, to)))
        .collect();
    for (entity, to) in links {
        if let Some(link) = world.get_mut::<Parent>(entity) {
            link.id = to;
        }
    }
    if !renamed.is_empty() {
        for &entity in touched {
            if world.is_alive(entity) {
                registry.remap_refs(world, entity, &|named| renamed.get(&named).copied());
            }
        }
    }
    // What hung under a bare copy, and what named a part by the id it left,
    // hangs under the kept one.
    hierarchy::resolve_parents(world);
}

/// The id the server holds the part `entity` by: derived from the
/// instance whose file has its record — the nearest instance above it —
/// and that record, as a sync names what it adds.
fn server_id(world: &World, entity: Entity) -> Option<SceneId> {
    let record = world.get::<PrefabPart>(entity)?.record;
    let root = hierarchy::ancestors(world, entity)
        .into_iter()
        .find(|&above| world.get::<PrefabInstance>(above).is_some())?;
    Some(SceneId::derived(*world.get::<SceneId>(root)?, record))
}
