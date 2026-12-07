//! The scene's ids, made the same on every run so the shipped file can be
//! compared byte for byte with what the generator writes.
//!
//! An entity the builder makes, or a model instance's root, gets an id
//! from its path of names (`Player/Model/Character`); a part inside a
//! model instance gets the id the engine's own spawn gives one,
//! [`SceneId::derived`] from its instance root's id and its record, so a
//! prefab sync of the stored instance agrees with it. The links between
//! entities — parents, a camera's target, a name tag's — are carried over.

use std::collections::{HashMap, HashSet};

use fanalor_ecs::{Entity, World};
use fanalor_scene::hierarchy::parent_of;
use fanalor_scene::{ComponentRegistry, Name, Parent, PrefabInstance, PrefabPart, SceneId};
use uuid::Uuid;

/// Gives every entity of `world` its settled id, and every link the one
/// it now names. Panics on two entities at one path of names: their ids
/// would be the same.
pub fn settle(world: &mut World, registry: &ComponentRegistry) {
    let entities: Vec<Entity> = world.query::<SceneId>().map(|(e, _)| e).collect();
    let mut settled: HashMap<Entity, SceneId> = HashMap::new();
    let mut paths = HashSet::new();
    for &entity in &entities {
        if instance_root(world, entity).is_none() {
            let path = path_of(world, entity);
            assert!(paths.insert(path.clone()), "two entities at {path}");
            settled.insert(entity, from_path(&path));
        }
    }
    for &entity in &entities {
        if let Some(root) = instance_root(world, entity) {
            let record = world.get::<PrefabPart>(entity).expect("a part").record;
            settled.insert(entity, SceneId::derived(settled[&root], record));
        }
    }

    let renamed: HashMap<SceneId, SceneId> = entities
        .iter()
        .map(|&entity| {
            (
                *world.get::<SceneId>(entity).expect("an id"),
                settled[&entity],
            )
        })
        .collect();
    assert_eq!(renamed.len(), entities.len(), "an id was shared");
    for &entity in &entities {
        world.insert(entity, settled[&entity]);
        if let Some(parent) = parent_of(world, entity) {
            world.insert(entity, Parent::resolved(settled[&parent], parent));
        }
        registry.remap_refs(world, entity, &|id| renamed.get(&id).copied());
    }
}

/// The root of the model instance `entity` is a part of — its nearest
/// ancestor that is an instance — or `None` for an entity in no instance,
/// or an instance's root itself.
fn instance_root(world: &World, entity: Entity) -> Option<Entity> {
    if world.get::<PrefabInstance>(entity).is_some() || world.get::<PrefabPart>(entity).is_none() {
        return None;
    }
    let mut at = parent_of(world, entity);
    while let Some(ancestor) = at {
        if world.get::<PrefabInstance>(ancestor).is_some() {
            return Some(ancestor);
        }
        at = parent_of(world, ancestor);
    }
    None
}

/// `entity`'s names from its root down, `/` between them.
fn path_of(world: &World, entity: Entity) -> String {
    let mut names = Vec::new();
    let mut at = Some(entity);
    while let Some(here) = at {
        let name = world.get::<Name>(here).map_or("?", |name| name.as_str());
        names.push(name.to_owned());
        at = parent_of(world, here);
    }
    names.reverse();
    names.join("/")
}

/// An id from `path`: a UUID v7 at time zero, its other bits a 128-bit
/// FNV-1a hash of the path — the same on every machine and in every
/// release of Rust, which `std`'s hasher does not promise.
fn from_path(path: &str) -> SceneId {
    const OFFSET: u128 = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d;
    const PRIME: u128 = 0x0000_0000_0100_0000_0000_0000_0000_013b;
    let hash = path.bytes().fold(OFFSET, |hash, byte| {
        (hash ^ u128::from(byte)).wrapping_mul(PRIME)
    });
    SceneId::derived(SceneId(Uuid::nil()), SceneId(Uuid::from_u128(hash)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_s_id_is_the_same_every_time_and_another_s_is_not() {
        assert_eq!(from_path("Player/Feet"), from_path("Player/Feet"));
        assert_ne!(from_path("Player/Feet"), from_path("Player/Model"));
        assert_eq!(from_path("Sun").0.get_version_num(), 7);
    }
}
