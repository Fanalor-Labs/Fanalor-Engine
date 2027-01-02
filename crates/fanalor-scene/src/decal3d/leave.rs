//! Decals a game leaves as it runs, no more than its limit.

use fanalor_ecs::{Entity, World};

use super::Decal3D;
use crate::{hierarchy, Transform3D};

/// Leaves `decal` in `world` at `at`, the oldest so left making room for it
/// past `limit`: a shot's hole, a step's print. Only those this left count,
/// and only they go — never one of a scene or a prefab, or one a game
/// spawned itself. With a limit of 0 none is left.
pub fn leave(
    world: &mut World,
    mut decal: Decal3D,
    at: Transform3D,
    limit: usize,
) -> Option<Entity> {
    // All the oldest at once, as the limit may be lower than it was.
    let last = keep_newest(world, limit.saturating_sub(1));
    if limit == 0 {
        return None;
    }
    decal.state.age = 0.0;
    decal.state.left = last + 1;
    let entity = world.spawn();
    world.insert(entity, at);
    world.insert(entity, decal);
    Some(entity)
}

/// Lets go of the oldest decals [`leave`] left in `world` past `limit`: one
/// lower than it was, held to at once and not by the next decal left.
pub fn hold_to(world: &mut World, limit: usize) {
    keep_newest(world, limit);
}

/// Despawns all but the `kept` newest that [`leave`] left; the place of the
/// last one left, 0 for none.
fn keep_newest(world: &mut World, kept: usize) -> u64 {
    let mut left: Vec<(u64, Entity)> = world
        .query::<Decal3D>()
        .filter(|(_, decal)| decal.state.left > 0)
        .map(|(entity, decal)| (decal.state.left, entity))
        .collect();
    left.sort_unstable_by_key(|(at, _)| *at);
    let last = left.last().map_or(0, |(at, _)| *at);
    let over = left.len().saturating_sub(kept);
    for &(_, entity) in left.iter().take(over) {
        hierarchy::despawn_recursive(world, entity);
    }
    last
}
