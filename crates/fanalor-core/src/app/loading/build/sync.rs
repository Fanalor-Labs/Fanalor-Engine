//! A load's prefab instances brought in step with their prefabs, as a
//! scene change brings the ones it read: one a unit — and, for a load given
//! up before it got to them, those that stay in the world all the same.

use std::collections::HashSet;

use fanalor_ecs::{Entity, World};
use fanalor_scene::{hierarchy, prefab, PrefabInstance};

use super::{Phase, SceneBuild};

use crate::app::spawning::prefab_store;
use crate::app::App;

impl SceneBuild {
    /// The entities it put in `world` in no instance it has brought in step.
    /// Whoever gives it up before it is done owes those that stay — a
    /// persistent one, with what hangs under it — the sync it did not get
    /// to ([`App::sync_left`]).
    pub(in crate::app::loading) fn unsynced(&self, world: &World) -> Vec<Entity> {
        let synced: HashSet<Entity> = match &self.phase {
            Phase::Syncing {
                instances, done, ..
            } => instances[..*done].iter().copied().collect(),
            Phase::Done(_) => return Vec::new(),
            _ => HashSet::new(),
        };
        self.entities()
            .iter()
            .copied()
            .filter(|&entity| world.is_alive(entity) && !synced.contains(&entity))
            .filter(|&entity| {
                synced.is_empty()
                    || hierarchy::ancestors(world, entity)
                        .iter()
                        .all(|above| !synced.contains(above))
            })
            .collect()
    }
}

impl App {
    /// Brings in step the instances among `left`, what a load given up
    /// leaves in the world unsynced ([`SceneBuild::unsynced`]).
    pub(in crate::app::loading) fn sync_left(&mut self, left: &[Entity]) {
        if !left.is_empty() {
            self.sync_arrived_instances(left);
            self.resolve_spawned();
        }
    }

    /// The prefab instances among `entities` not inside another of them:
    /// what syncing walks.
    pub(super) fn instance_roots(&self, entities: &[Entity]) -> Vec<Entity> {
        entities
            .iter()
            .copied()
            .filter(|&entity| self.world.get::<PrefabInstance>(entity).is_some())
            .filter(|&entity| {
                hierarchy::ancestors(&self.world, entity)
                    .iter()
                    .all(|ancestor| self.world.get::<PrefabInstance>(*ancestor).is_none())
            })
            .collect()
    }

    /// Brings the instance at `root` in step with its prefab, resolving
    /// whatever that changed.
    pub(super) fn sync_instance(&mut self, root: Entity) {
        let Some(source) = self
            .world
            .get::<PrefabInstance>(root)
            .map(|link| link.source.clone())
        else {
            return;
        };
        let prefabs = prefab_store(&mut self.prefabs, &self.asset_root, &self.registry);
        match prefab::sync_in(&mut self.world, &self.registry, prefabs, root) {
            Ok(report) => {
                self.spawned.extend(report.touched);
                self.resolve_spawned();
            }
            Err(error) => log::error!(
                "could not bring an instance of {} in step with it: {error}",
                source.as_str()
            ),
        }
    }
}
