//! The replicated records a client sets aside of its level, their prefab
//! instances brought in step with their files.
//!
//! What a load spawns is synced in the world, and these it does not spawn:
//! each comes in when the server sends it, spawned from its records
//! (`ReplicationClient::keep_level`). So they are synced here, once and
//! before they are set aside, as the prefab store reads the instances
//! stored in a prefab: in a world of their own, and written back out. An
//! instance saved as its root alone, or with an older copy of its prefab,
//! then arrives whole — a part its prefab gained under the id the server's
//! own sync gave it, so a replicated one waits for its copy too — and
//! nothing has to be synced while it is played.

use std::collections::HashSet;

use fanalor_ecs::{Entity, World};
use fanalor_scene::format::{record_entity, spawn_records, EntityRecord};
use fanalor_scene::{hierarchy, prefab, Parent, PrefabInstance, SceneError, SceneId};

use crate::app::spawning::prefab_store;
use crate::app::App;

impl App {
    /// `records`, a client's level's replicated ones, with their prefab
    /// instances in step; as they came when they would not read (logged).
    pub(super) fn in_step(&mut self, records: Vec<EntityRecord>) -> Vec<EntityRecord> {
        let linked = |record: &EntityRecord| record.components.contains_key(PrefabInstance::NAME);
        if !records.iter().any(linked) {
            return records;
        }
        match self.synced(&records) {
            Ok(synced) => synced,
            Err(error) => {
                log::warn!(
                    "the level's replicated instances are not brought in step with their \
                     prefabs: {error}"
                );
                records
            }
        }
    }

    fn synced(&mut self, records: &[EntityRecord]) -> Result<Vec<EntityRecord>, SceneError> {
        let mut level = World::new();
        let entities = spawn_records(records, &self.registry, &mut level)?;
        // What some of them hang under is spawned with the rest of the
        // level: held here by its id alone, for the links to find.
        let here: HashSet<SceneId> = records.iter().map(|record| record.id).collect();
        let elsewhere: HashSet<SceneId> = level
            .query::<Parent>()
            .map(|(_, link)| link.id)
            .filter(|id| !here.contains(id))
            .collect();
        let mut outside = HashSet::new();
        for id in elsewhere {
            let entity = level.spawn();
            level.insert(entity, id);
            outside.insert(entity);
        }
        hierarchy::resolve_parents(&mut level);

        // One that hangs under what is not here may be a part of an instance
        // there, whose file says what it is: only its own link tells.
        let own = |entity: Entity| {
            level.get::<PrefabInstance>(entity).is_some_and(|link| {
                let above = hierarchy::ancestors(&level, entity);
                link.own || !above.iter().any(|entity| outside.contains(entity))
            })
        };
        let instances: Vec<Entity> = entities.iter().copied().filter(|&e| own(e)).collect();
        let prefabs = prefab_store(&mut self.prefabs, &self.asset_root, &self.registry);
        prefab::sync_among(&mut level, &self.registry, prefabs, &instances);

        // As they came, then what the prefabs have gained.
        let mut listed: HashSet<Entity> = entities.iter().copied().collect();
        listed.extend(outside);
        let gained = level.entities().filter(|entity| !listed.contains(entity));
        let all: Vec<Entity> = entities.into_iter().chain(gained).collect();
        all.into_iter()
            .filter_map(|entity| record_entity(&level, &self.registry, entity))
            .collect()
    }
}
