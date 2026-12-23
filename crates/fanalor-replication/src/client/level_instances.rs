//! A level's prefab instances that a scene load set aside, brought in step
//! with their prefabs once the server's spawns bring them back.
//!
//! A client's scene load leaves the level's replicated records out and
//! sets them aside ([`ReplicationClient::keep_level`]); the sync that
//! follows a load finds none of them in the world. When the server's spawn
//! of one arrives it is spawned from those records — as the file has it:
//! an instance saved as its root alone is a root with nothing under it,
//! and a part added to its prefab since is missing (#253). So once a
//! snapshot is in and what came back hangs under its parents, the
//! instances among it are synced, as the server's were when it opened the
//! level: every part the sync adds is under `SceneId::derived` from the
//! instance's id and its record, as on the server, so both ends agree.

use std::collections::HashSet;

use fanalor_assets::AssetPath;
use fanalor_ecs::{Entity, World};
use fanalor_scene::{hierarchy, prefab, ComponentRegistry, PrefabInstance, Prefabs, Replicated};

use super::ReplicationClient;

impl ReplicationClient {
    /// Syncs the prefab instances among `restored` — what this snapshot
    /// spawned from a level's set-aside records — with their files, and
    /// pushes what changed on `made`. Nothing to do, and no cost, when none
    /// came back.
    ///
    /// One sync for the whole snapshot (`prefab::sync_sources`, one map of
    /// the world's links), after the parents are resolved. A replicated
    /// part it adds is the server's to send, as a prefab spawned by path
    /// leaves it (`spawn::from_prefab`): the local copy is despawned, or it
    /// would stand beside the server's. A replicated component the sync
    /// put back as the file has it is given the server's value again: the
    /// server sends a value only when it changes.
    pub(super) fn sync_level_instances(
        &self,
        world: &mut World,
        registry: &ComponentRegistry,
        prefabs: Option<&mut Prefabs>,
        restored: &[Entity],
        made: &mut Vec<Entity>,
    ) {
        let Some(prefabs) = prefabs else {
            return;
        };
        let mut sources: Vec<AssetPath> = Vec::new();
        for &entity in restored {
            if let Some(link) = world.get::<PrefabInstance>(entity) {
                if !sources.contains(&link.source) {
                    sources.push(link.source.clone());
                }
            }
        }
        if sources.is_empty() {
            return;
        }
        let replicated_before: HashSet<Entity> = world
            .query::<Replicated>()
            .map(|(entity, _)| entity)
            .collect();
        let report = prefab::sync_sources(world, registry, prefabs, &sources);
        for &entity in &report.touched {
            if !world.is_alive(entity) {
                continue;
            }
            if world.get::<Replicated>(entity).is_some() && !replicated_before.contains(&entity) {
                hierarchy::despawn_recursive(world, entity);
                continue;
            }
            self.reapply_server_values(world, registry, entity);
        }
        made.extend(
            report
                .touched
                .iter()
                .copied()
                .filter(|&entity| world.is_alive(entity)),
        );
    }

    /// Puts the server's last value of each replicated component back on
    /// `entity`, if the server sends it.
    fn reapply_server_values(
        &self,
        world: &mut World,
        registry: &ComponentRegistry,
        entity: Entity,
    ) {
        let (Some(schema), Some(bound)) = (
            self.schema.as_ref(),
            self.by_entity
                .get(&entity)
                .and_then(|id| self.bound.get(id)),
        ) else {
            return;
        };
        for (index, value) in bound.mirror.iter().enumerate() {
            let (Some(value), Some(Some(component))) = (value, schema.local.get(index).copied())
            else {
                continue;
            };
            if let Err(error) = registry.apply_replicated(component, world, entity, value) {
                log::warn!("{}: {error}", component.name);
            }
        }
    }
}
