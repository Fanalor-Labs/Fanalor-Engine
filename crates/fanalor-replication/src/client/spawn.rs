//! Making the client's copy of an entity the server spawned.
//!
//! By id first: a level loaded on both ends from one file has the same
//! [`SceneId`]s, and its entities are adopted rather than doubled. Then
//! what was set aside under that id when it went out of interest
//! ([`Stash`]), spawned back as it was. Then by
//! prefab: the client spawns the prefab the server did — the sprite, the
//! collider, the children that only draw — and the replicated components
//! are laid over it. Godot's `MultiplayerSpawner` spawns by scene path and
//! Unity's Netcode by prefab hash for the same reason: what never changes
//! in play should not be on the wire. Last, a bare entity, for one spawned
//! from code.

use std::collections::HashMap;

use fanalor_assets::AssetPath;
use fanalor_ecs::{Entity, World};
use fanalor_net::PeerId;
use fanalor_scene::{
    hierarchy, prefab, ComponentRegistry, Parent, Placement, Prefabs, Replicated, SceneId,
};

use super::stash::Stash;
use crate::wire::Spawn;
use crate::NetOwner;

/// Where the world's ids are, built the first time a snapshot needs it.
pub(crate) type SceneIndex = Option<HashMap<SceneId, Entity>>;

/// What a spawn may come from besides the world and the prefabs.
pub(crate) struct Sources<'a> {
    /// Whether an entity of the world is already another replicated one's.
    pub(crate) bound: &'a dyn Fn(Entity) -> bool,
    /// What went out of interest.
    pub(crate) stash: &'a mut Stash,
    /// Set when something came out of the stash: its parents are left to
    /// resolve once the snapshot is in.
    pub(crate) restored: &'a mut bool,
    /// What came out of the stash that a scene load had set aside: its
    /// prefab instances are brought in step once the snapshot is in
    /// (`level_instances.rs`).
    pub(crate) from_level: &'a mut Vec<Entity>,
}

/// The client's entity for `spawn`, made or adopted; every entity made is
/// pushed on `made`, for the loop to resolve its assets.
pub(crate) fn create(
    world: &mut World,
    registry: &ComponentRegistry,
    prefabs: Option<&mut Prefabs>,
    spawn: &Spawn,
    index: &mut SceneIndex,
    sources: &mut Sources<'_>,
    made: &mut Vec<Entity>,
) -> Entity {
    let index = index.get_or_insert_with(|| {
        world
            .query::<SceneId>()
            .map(|(entity, id)| (*id, entity))
            .collect()
    });
    if let Some(&entity) = index.get(&spawn.id) {
        if world.is_alive(entity) && !(sources.bound)(entity) {
            set_owner(world, entity, spawn.owner);
            if world.get::<Replicated>(entity).is_none() {
                world.insert(entity, Replicated::default());
            }
            return entity;
        }
    }
    let level = sources.stash.is_level(spawn.id);
    if let Some(entities) = sources.stash.restore(world, registry, spawn.id) {
        *sources.restored = true;
        if level {
            sources.from_level.extend_from_slice(&entities);
        }
        let entity = entities[0];
        // Everything that came back, not its top alone: a part under it the
        // server sends on its own later in this snapshot is found by its id.
        for &back in &entities {
            if let Some(&id) = world.get::<SceneId>(back) {
                index.insert(id, back);
            }
        }
        made.extend(entities);
        if world.get::<Replicated>(entity).is_none() {
            world.insert(entity, Replicated::default());
        }
        set_owner(world, entity, spawn.owner);
        index.insert(spawn.id, entity);
        return entity;
    }

    let entity = spawn
        .prefab
        .as_deref()
        .and_then(|path| from_prefab(world, registry, prefabs, path, spawn.id, made))
        .unwrap_or_else(|| {
            let entity = world.spawn();
            made.push(entity);
            entity
        });
    world.insert(entity, spawn.id);
    if world.get::<Replicated>(entity).is_none() {
        world.insert(entity, Replicated::default());
    }
    set_owner(world, entity, spawn.owner);
    index.insert(spawn.id, entity);
    entity
}

/// The owner a spawn names, or none.
pub(crate) fn set_owner(world: &mut World, entity: Entity, owner: Option<u32>) {
    match owner {
        Some(peer) => {
            world.insert(entity, NetOwner(PeerId(peer)));
        }
        None => {
            world.remove::<NetOwner>(entity);
        }
    }
}

/// The client's copy of the prefab at `path`, its root under the server's
/// `id`.
///
/// The spawn gives every entity of the copy a fresh id, and the root's is
/// replaced by the server's here: the links the copy's own entities hold
/// to its root — a child's [`Parent`](fanalor_scene::Parent), a joint, a
/// camera's target — are moved to that id with it. Left on the fresh one,
/// a child named a parent no entity has, and the next
/// [`hierarchy::resolve_parents`] cut it loose: a player's model drawn at
/// the world's origin instead of on its capsule (stage 162).
fn from_prefab(
    world: &mut World,
    registry: &ComponentRegistry,
    prefabs: Option<&mut Prefabs>,
    path: &str,
    id: SceneId,
    made: &mut Vec<Entity>,
) -> Option<Entity> {
    let prefabs = prefabs?;
    let path = match AssetPath::new(path) {
        Ok(path) => path,
        Err(error) => {
            log::warn!("the server named prefab {path:?}, not a path here: {error}");
            return None;
        }
    };
    let handle = prefabs.load(&path);
    let prefab = prefabs.try_get(handle)?;
    let instance = match prefab::spawn(world, registry, prefab, Placement::AsAuthored) {
        Ok(instance) => instance,
        Err(error) => {
            log::warn!("prefab {path:?} would not spawn for a replicated entity: {error}");
            return None;
        }
    };
    let root = instance.root()?;
    if let Some(fresh) = world.get::<SceneId>(root).copied() {
        rename(world, registry, &instance.entities, fresh, id);
    }
    // A replicated part of the prefab is its own entity on the server, and
    // comes in its own spawn: the local copy would be a second one.
    for &entity in &instance.entities {
        if entity != root && world.is_alive(entity) && world.get::<Replicated>(entity).is_some() {
            hierarchy::despawn_recursive(world, entity);
        }
    }
    made.extend(
        instance
            .entities
            .iter()
            .copied()
            .filter(|&e| world.is_alive(e)),
    );
    Some(root)
}

/// Gives the entity with id `from` among `entities` the id `to`, and moves
/// every link of `entities` that named `from` to `to`.
fn rename(
    world: &mut World,
    registry: &ComponentRegistry,
    entities: &[Entity],
    from: SceneId,
    to: SceneId,
) {
    for &entity in entities {
        if world.get::<SceneId>(entity) == Some(&from) {
            world.insert(entity, to);
        }
        if let Some(link) = world.get_mut::<Parent>(entity) {
            if link.id == from {
                link.id = to;
            }
        }
        registry.remap_refs(world, entity, &|named| (named == from).then_some(to));
    }
}

#[cfg(test)]
mod tests {
    use fanalor_render::glam::{Quat, Vec3};
    use fanalor_scene::Transform3D;

    use super::*;

    #[test]
    fn a_3d_prefab_spawns_as_authored_for_a_replicated_entity() {
        // The server's placement arrives as the replicated transform; the
        // client's copy must not move the root on its own first.
        let root = fanalor_testkit::scratch_root();
        let authored = Transform3D::from_translation(Vec3::new(4.0, 1.0, -2.0))
            .with_rotation(Quat::from_rotation_y(0.5));
        let mut source = World::new();
        let ship = source.spawn();
        source.insert(ship, SceneId::new());
        source.insert(ship, authored);
        let registry = ComponentRegistry::with_defaults();
        fanalor_scene::format::save(&source, &registry, &root.join("ship.prefab.ron"))
            .expect("the fixture writes");
        let mut prefabs = Prefabs::new(&root);
        let mut world = World::new();
        let mut made = Vec::new();

        let entity = from_prefab(
            &mut world,
            &registry,
            Some(&mut prefabs),
            "ship.prefab.ron",
            SceneId::new(),
            &mut made,
        )
        .expect("spawned");

        assert_eq!(world.get::<Transform3D>(entity), Some(&authored));
        assert_eq!(made, vec![entity]);
    }

    #[test]
    fn a_prefab_s_children_follow_its_root_to_the_server_s_id() {
        // A player and its model, a child: the client's copy must keep the
        // model under the player once the root carries the server's id, and
        // through any later pass that resolves the world's parents.
        let root = fanalor_testkit::scratch_root();
        let mut source = World::new();
        let player = source.spawn();
        let player_id = SceneId::new();
        source.insert(player, player_id);
        source.insert(player, Transform3D::default());
        let model = source.spawn();
        source.insert(model, SceneId::new());
        source.insert(
            model,
            Transform3D::from_translation(Vec3::new(0.0, -0.9, 0.0)),
        );
        source.insert(model, Parent::new(player_id));
        let registry = ComponentRegistry::with_defaults();
        fanalor_scene::format::save(&source, &registry, &root.join("player.prefab.ron"))
            .expect("the fixture writes");
        let mut prefabs = Prefabs::new(&root);
        let mut world = World::new();
        let mut made = Vec::new();
        let server_id = SceneId::new();

        let entity = from_prefab(
            &mut world,
            &registry,
            Some(&mut prefabs),
            "player.prefab.ron",
            server_id,
            &mut made,
        )
        .expect("spawned");
        hierarchy::resolve_parents(&mut world);

        assert_eq!(world.get::<SceneId>(entity), Some(&server_id));
        let child = made
            .iter()
            .copied()
            .find(|&e| e != entity)
            .expect("the model was spawned");
        let link = world.get::<Parent>(child).expect("still parented");
        assert_eq!((link.id, link.entity), (server_id, Some(entity)));
    }
}
