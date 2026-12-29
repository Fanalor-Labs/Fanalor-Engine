//! Keeping the world's prefab instances in step with their files: every one
//! when the world first meets the store, a scene's own when it is read, and
//! a prefab's when it is hot reloaded. See `fanalor_scene::prefab::sync`.

use fanalor_assets::AssetPath;
use fanalor_ecs::Entity;
use fanalor_scene::prefab;

use super::spawning::prefab_store;
use super::App;

impl App {
    /// Syncs every instance in the world, queueing what changed for its
    /// assets to be looked up again. Before the first frame only: later it
    /// would undo what the game changed.
    pub(super) fn sync_all_instances(&mut self) {
        let prefabs = prefab_store(&mut self.prefabs, &self.asset_root, &self.registry);
        let report = prefab::sync_all(&mut self.world, &self.registry, prefabs);
        self.spawned.extend(report.touched);
    }

    /// Syncs the instances among `arrived`, what a scene just brought: one
    /// saved with an older copy of its prefab, or as its root alone, is
    /// whole and in step before anything reads it. Those that were there
    /// already keep what the game changed on them since they came, which
    /// nothing records as an override.
    pub(super) fn sync_arrived_instances(&mut self, arrived: &[Entity]) {
        let prefabs = prefab_store(&mut self.prefabs, &self.asset_root, &self.registry);
        let report = prefab::sync_among(&mut self.world, &self.registry, prefabs, arrived);
        self.spawned.extend(report.touched);
    }

    /// Re-reads `path` if it is a prefab the store has loaded, and syncs its
    /// instances — and those of every variant and outer prefab that follows
    /// it — what a game changed on one included, as its author asked to see
    /// the file. Returns whether it was one.
    pub(super) fn reload_prefab(&mut self, path: &AssetPath) -> bool {
        let Some(prefabs) = self.prefabs.as_mut() else {
            return false;
        };
        let changed = prefabs.reload(path);
        if changed.is_empty() {
            return false;
        }
        let report = prefab::sync_sources(&mut self.world, &self.registry, prefabs, &changed);
        self.spawned.extend(report.touched);
        true
    }
}

#[cfg(test)]
mod tests;
