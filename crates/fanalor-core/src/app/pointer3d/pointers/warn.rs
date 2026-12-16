//! A [`Pickable`] no ray can meet, said once.

use fanalor_ecs::{Entity, World};
use fanalor_scene::{Camera3D, Collider3D, Name, Pickable, Transform3D};

use super::Pointer3D;

impl Pointer3D {
    /// Says once, for each [`Pickable`] on an entity with no 3D collider
    /// and no 3D body, that it picks nothing.
    pub(super) fn warn_unpickable(&mut self, world: &World) {
        self.warned.retain(|&entity| world.is_alive(entity));
        for (entity, _) in world.query::<Pickable>() {
            if can_be_picked(world, entity) || !self.warned.insert(entity) {
                continue;
            }
            let name = world
                .get::<Name>(entity)
                .map_or_else(|| format!("{entity:?}"), |name| name.as_str().to_owned());
            let three_d = world.get::<Transform3D>(entity).is_some()
                || world.get::<Camera3D>(entity).is_some();
            if three_d {
                log::warn!(
                    "{name} is Pickable but has no 3D collider or body: no pointer can meet it"
                );
            } else {
                log::warn!("{name} is Pickable with no 3D collider: 2D picking is not built");
            }
        }
    }
}

/// Whether a ray can name `entity`: it has a 3D collider, or it is a 3D
/// body, which its compound's colliders name.
fn can_be_picked(world: &World, entity: Entity) -> bool {
    world.get::<Collider3D>(entity).is_some()
        || fanalor_physics3d::colliders::owner::of(world, entity) == Some(entity)
}
