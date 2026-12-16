//! A [`Pickable`] no ray can meet, said once — after it has had time to
//! get its collider.

use fanalor_ecs::{Entity, World};
use fanalor_scene::{Camera3D, Collider3D, Name, Pickable, Transform3D};

use super::Pointer3D;

/// Frames a [`Pickable`] may go without a 3D collider or body before it is
/// said to pick nothing: a collider a tick adds a few frames later, or a
/// model's that comes with its load, is no mistake.
pub(super) const PATIENCE: u32 = 30;

/// Where a [`Pickable`] stands with the warning.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Check {
    /// It has had no collider for this many frames.
    Waiting(u32),
    /// It had one when looked at, or was said to have none: not looked at
    /// again while it lives marked.
    Settled,
}

impl Pointer3D {
    /// Says once, for each [`Pickable`] that has gone [`PATIENCE`] frames
    /// on an entity with no 3D collider and no 3D body, that it picks
    /// nothing. Only one still waiting is looked at — its hierarchy walked
    /// for a body — so a settled one costs a lookup a frame. Unmarked or
    /// despawned, it is forgotten: marked again, it is looked at afresh.
    pub(super) fn warn_unpickable(&mut self, world: &World) {
        self.checked
            .retain(|&entity, _| world.is_alive(entity) && world.get::<Pickable>(entity).is_some());
        for (entity, _) in world.query::<Pickable>() {
            let waited = match self.checked.get(&entity) {
                Some(Check::Settled) => continue,
                Some(Check::Waiting(frames)) => *frames,
                None => 0,
            };
            let check = if can_be_picked(world, entity) {
                Check::Settled
            } else if waited + 1 < PATIENCE {
                Check::Waiting(waited + 1)
            } else {
                warn(world, entity);
                Check::Settled
            };
            self.checked.insert(entity, check);
        }
    }
}

/// The warning that `entity`'s mark picks nothing.
fn warn(world: &World, entity: Entity) {
    let name = world
        .get::<Name>(entity)
        .map_or_else(|| format!("{entity:?}"), |name| name.as_str().to_owned());
    let three_d =
        world.get::<Transform3D>(entity).is_some() || world.get::<Camera3D>(entity).is_some();
    if three_d {
        log::warn!("{name} is Pickable but has no 3D collider or body: no pointer can meet it");
    } else {
        log::warn!("{name} is Pickable with no 3D collider: 2D picking is not built");
    }
}

/// Whether a ray can name `entity`: it has a 3D collider, or it is a 3D
/// body, which its compound's colliders name.
fn can_be_picked(world: &World, entity: Entity) -> bool {
    world.get::<Collider3D>(entity).is_some()
        || fanalor_physics3d::colliders::owner::of(world, entity) == Some(entity)
}
