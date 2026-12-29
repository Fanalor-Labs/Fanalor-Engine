//! Which colliders the log has been told do not collide, and why.

use fanalor_ecs::hash::FastMap;
use fanalor_ecs::Entity;
use fanalor_scene::Collider3D;

/// What was last said of each collider left out, so that a step or a query
/// that finds it so again — every tick, at whatever scale it is then — says
/// nothing: only another component, or another reason, is news.
#[derive(Default)]
pub(super) struct Said(FastMap<Entity, (Collider3D, String)>);

impl Said {
    /// Of how many colliders something was said.
    pub(super) fn len(&self) -> usize {
        self.0.len()
    }

    /// Says in the log why `entity`'s `collider` is left out, unless that is
    /// what was last said of it.
    pub(super) fn say(&mut self, entity: Entity, collider: &Collider3D, why: &str) {
        let known = self.0.get(&entity);
        if known.is_some_and(|(of, said)| said == why && of == collider) {
            return;
        }
        log::warn!("{entity:?}'s Collider3D does not collide: {why}");
        self.0.insert(entity, (collider.clone(), why.to_owned()));
    }

    /// Forgets what was said of `entity`: its collider went, or became
    /// another.
    pub(super) fn forget(&mut self, entity: Entity) {
        self.0.remove(&entity);
    }

    /// Forgets what was said of `entity` unless it was of `collider`, now
    /// solid: at another scale the same one may not be.
    pub(super) fn solid(&mut self, entity: Entity, collider: &Collider3D) {
        if self.0.get(&entity).is_some_and(|(of, _)| of != collider) {
            self.forget(entity);
        }
    }

    /// Forgets every collider `there` answers false for.
    pub(super) fn keep(&mut self, there: impl Fn(Entity) -> bool) {
        self.0.retain(|entity, _| there(*entity));
    }
}
