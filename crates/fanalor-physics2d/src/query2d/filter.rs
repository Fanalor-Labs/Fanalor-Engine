//! Which colliders a query may find.
//!
//! The filter itself is shared by both dimensions (`fanalor_scene::QueryFilter`);
//! what is 2D is reading a collider's layers and sensor mark off its entity.

use fanalor_ecs::{Entity, World};
use fanalor_scene::{CollisionLayers, Sensor};

pub use fanalor_scene::QueryFilter;

/// Whether `filter` may find the collider on `entity`: a 2D collider is
/// its own owner, its layers and sensor mark its own.
pub(super) fn allows(filter: &QueryFilter, world: &World, entity: Entity) -> bool {
    let layers = world
        .get::<CollisionLayers>(entity)
        .copied()
        .unwrap_or_default();
    filter.admits(
        entity,
        entity,
        &layers,
        world.get::<Sensor>(entity).is_some(),
    )
}
