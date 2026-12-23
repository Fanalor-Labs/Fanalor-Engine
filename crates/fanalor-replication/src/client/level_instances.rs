//! A level's prefab instances that a scene load set aside, brought in step
//! with their prefabs once the server's spawns bring them back.
//!
//! A client's scene load leaves the level's replicated records out and
//! sets them aside ([`ReplicationClient::keep_level`](super::ReplicationClient::keep_level));
//! the sync that follows a load finds none of them in the world. When the
//! server's spawn of one arrives it is spawned from those records — as the
//! file has it: an instance saved as its root alone is a root with nothing
//! under it, and a part added to its prefab since is missing (#253). So
//! once a snapshot is in and what came back hangs under its parents, the
//! instances that came back are synced, each on its own (`prefab::sync_in`)
//! — never another copy of the same prefab, which the game may have
//! changed since it was spawned. Every part the sync adds is under
//! `SceneId::derived` from its instance's id and its record, as the
//! server's sync gave it, so both ends agree.
//!
//! A replicated part the sync adds is despawned at once, as a prefab
//! spawned by path leaves one (`spawn::from_prefab`): the server's spawn
//! of it is the part, with its replicated components alone. Kept, it would
//! wait for a spawn that may never come — the server took it — or stand
//! beside the level's own copy of it, sent in a later snapshot. Dressing a
//! client's replicated parts (name, sprite, place under the instance)
//! needs the server to send its hierarchy, or a safe rule for adopting
//! one: not yet.

use std::collections::{HashMap, HashSet};

use fanalor_ecs::{Entity, World};
use fanalor_scene::hierarchy::{self, ChildIndex};
use fanalor_scene::{prefab, ComponentRegistry, PrefabInstance, Prefabs, Replicated};

use super::stash::{KeepIds, Stash};
use super::{Bound, Schema};
use crate::wire::NetId;

/// What a client knows of the entities the server sends — the values a
/// synced one is given back — and where a level's part waiting for the
/// server is set aside.
pub(super) struct Bindings<'a> {
    pub(super) schema: &'a Schema,
    pub(super) bound: &'a HashMap<NetId, Bound>,
    pub(super) by_entity: &'a HashMap<Entity, NetId>,
    pub(super) stash: &'a mut Stash,
}

/// Syncs the prefab instances among `restored` — what this snapshot
/// spawned from a level's set-aside records — with their files, and
/// pushes what the sync spawned or changed on `made`. Nothing to do, and
/// no cost, when nothing came back.
///
/// Called once the snapshot's parents are resolved. Only the instances
/// that came back are synced, the outermost of them (an inner one is
/// synced with its own file by its outer one's sync; one nested in
/// another's file, by the instance whose file holds it). A replicated part
/// the sync spawned is despawned: the server sends its own. One the level
/// brought, which the prefab has made replicated since, is the level's: it
/// stays where the server's spawn of it has already found it by its id
/// (`spawn::create`), and is otherwise set aside as the level's other
/// replicated entities are — dressed when the server sends it, never seen
/// if the server took it. A replicated component the sync put back as the file has it is
/// the server's again: its last value, or gone when the server's entity
/// has none.
pub(super) fn sync_level_instances(
    world: &mut World,
    registry: &ComponentRegistry,
    prefabs: Option<&mut Prefabs>,
    restored: &[Entity],
    bindings: Bindings<'_>,
    made: &mut Vec<Entity>,
) {
    if restored.is_empty() {
        return;
    }
    let Some(prefabs) = prefabs else {
        return;
    };
    let roots = outermost_instances(world, restored);
    if roots.is_empty() {
        return;
    }
    // What the instances held before: anything else in them after is what
    // the sync spawned, whatever it carries.
    let index = ChildIndex::new(world);
    let before: HashSet<Entity> = roots
        .iter()
        .flat_map(|&root| std::iter::once(root).chain(index.descendants(root)))
        .collect();
    drop(index);
    let mut touched = Vec::new();
    for root in roots {
        // An instance that will not sync is logged where it failed.
        if let Ok(report) = prefab::sync_in(world, registry, prefabs, root) {
            touched.extend(report.touched);
        }
    }
    for &entity in &touched {
        if !world.is_alive(entity)
            || world.get::<Replicated>(entity).is_none()
            || bindings.by_entity.contains_key(&entity)
        {
            continue;
        }
        if before.contains(&entity) {
            // The level's, replicated since: the server's to send.
            let by_entity = bindings.by_entity;
            let ids = KeepIds {
                net_id: &|e| by_entity.get(&e).copied(),
                stays: &|e| by_entity.contains_key(&e),
            };
            bindings.stash.keep_for_level(
                world,
                registry,
                &bindings.schema.replicated,
                entity,
                &ids,
            );
        } else {
            // What the sync spawned that the server sends on its own.
            hierarchy::despawn_recursive(world, entity);
        }
    }
    let restored: HashSet<Entity> = restored.iter().copied().collect();
    let mut seen = HashSet::new();
    for entity in touched {
        if !world.is_alive(entity) || !seen.insert(entity) {
            continue;
        }
        let bound = bindings
            .by_entity
            .get(&entity)
            .and_then(|id| bindings.bound.get(id));
        if let Some(bound) = bound {
            server_values(world, registry, bindings.schema, bound, entity);
        }
        if !restored.contains(&entity) {
            made.push(entity);
        }
    }
}

/// What to sync for the prefab instances among `restored`: each one's
/// sync root ([`sync_root`]), but those another of them is above, in the
/// order they came back.
fn outermost_instances(world: &World, restored: &[Entity]) -> Vec<Entity> {
    let mut wanted = Vec::new();
    let mut taken = HashSet::new();
    for &entity in restored {
        if world.is_alive(entity) && world.get::<PrefabInstance>(entity).is_some() {
            let root = sync_root(world, entity);
            if taken.insert(root) {
                wanted.push(root);
            }
        }
    }
    wanted
        .iter()
        .copied()
        .filter(|&root| {
            hierarchy::ancestors(world, root)
                .iter()
                .all(|above| !taken.contains(above))
        })
        .collect()
}

/// The instance whose sync brings `instance` in step: itself when it is
/// an instance in its own right ([`PrefabInstance::own`]) or nothing is
/// above it; otherwise a part of the instance around it, whose file holds
/// its record — that one's, and so on outwards.
fn sync_root(world: &World, instance: Entity) -> Entity {
    let mut at = instance;
    loop {
        let own = world.get::<PrefabInstance>(at).is_some_and(|link| link.own);
        if own {
            return at;
        }
        let above = hierarchy::ancestors(world, at)
            .into_iter()
            .find(|&above| world.get::<PrefabInstance>(above).is_some());
        match above {
            Some(above) => at = above,
            None => return at,
        }
    }
}

/// Puts the server's state of each replicated component back on `entity`:
/// its last value, or none when the server's entity has none.
fn server_values(
    world: &mut World,
    registry: &ComponentRegistry,
    schema: &Schema,
    bound: &Bound,
    entity: Entity,
) {
    for (index, value) in bound.mirror.iter().enumerate() {
        let Some(Some(component)) = schema.local.get(index).copied() else {
            continue;
        };
        match value {
            Some(value) => {
                if let Err(error) = registry.apply_replicated(component, world, entity, value) {
                    log::warn!("{}: {error}", component.name);
                }
            }
            None => registry.remove_replicated(component, world, entity),
        }
    }
}
