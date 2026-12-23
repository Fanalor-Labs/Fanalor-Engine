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

use std::collections::{HashMap, HashSet};

use fanalor_ecs::{Entity, World};
use fanalor_scene::hierarchy::{self, ChildIndex};
use fanalor_scene::{prefab, ComponentRegistry, PrefabInstance, Prefabs, Replicated};

use super::{Bound, Schema};
use crate::wire::NetId;

mod adopt;

/// What a client knows of the entities the server sends: what a synced
/// part is bound to, and the values it is given back.
pub(super) struct Bindings<'a> {
    pub(super) schema: &'a Schema,
    pub(super) bound: &'a mut HashMap<NetId, Bound>,
    pub(super) by_entity: &'a mut HashMap<Entity, NetId>,
}

/// Syncs the prefab instances among `restored` — what this snapshot
/// spawned from a level's set-aside records — with their files, and
/// pushes what the sync spawned or changed on `made`. Nothing to do, and
/// no cost, when nothing came back.
///
/// Called once the snapshot's parents are resolved. Only the instances
/// that came back are synced, the outermost of them (an inner one is
/// synced with its own file by its outer one's sync). A replicated part
/// the sync spawned, or made replicated, is the server's own entity: kept
/// under the id the server holds it by, for the server's spawn to adopt,
/// or — the server's bare copy already here — given that copy's binding
/// in its place (`adopt.rs`). A replicated component the sync put back as the
/// file has it is the server's again: its last value, or gone when the
/// server's entity has none.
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
    // Replicated now and bound to nothing: a part the sync spawned, or one
    // the level brought that the prefab has made replicated since.
    let mut unbound = Vec::new();
    let mut seen = HashSet::new();
    for &entity in &touched {
        if world.is_alive(entity)
            && world.get::<Replicated>(entity).is_some()
            && !bindings.by_entity.contains_key(&entity)
            && seen.insert(entity)
        {
            unbound.push((entity, !before.contains(&entity)));
        }
    }
    adopt::bind_replicated_parts(
        world,
        registry,
        &unbound,
        &touched,
        bindings.bound,
        bindings.by_entity,
    );
    let restored: HashSet<Entity> = restored.iter().copied().collect();
    seen.clear();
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

/// The prefab instance roots among `restored` that no other of them is
/// above, in the order they came back.
fn outermost_instances(world: &World, restored: &[Entity]) -> Vec<Entity> {
    let instances: HashSet<Entity> = restored
        .iter()
        .copied()
        .filter(|&entity| world.is_alive(entity) && world.get::<PrefabInstance>(entity).is_some())
        .collect();
    let mut roots = Vec::new();
    let mut taken = HashSet::new();
    for &entity in restored {
        if instances.contains(&entity)
            && hierarchy::ancestors(world, entity)
                .iter()
                .all(|above| !instances.contains(above))
            && taken.insert(entity)
        {
            roots.push(entity);
        }
    }
    roots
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
