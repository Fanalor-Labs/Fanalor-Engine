//! A world's replicated entities counted by dimension, for the Network
//! window and the bridge.

use fanalor_ecs::World;
use fanalor_scene::{Replicated, Transform2D, Transform3D};

/// How many replicated entities a world holds, and of which dimension.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct ReplicatedCounts {
    /// Every replicated entity, with a transform or without.
    pub(crate) all: usize,
    /// Those placed in the 2D world: a `Transform2D`.
    pub(crate) d2: usize,
    /// Those placed in the 3D world: a `Transform3D`.
    pub(crate) d3: usize,
}

impl ReplicatedCounts {
    /// Counts `world`'s replicated entities.
    pub(crate) fn of(world: &World) -> Self {
        world
            .query::<Replicated>()
            .fold(Self::default(), |mut counts, (entity, _)| {
                counts.all += 1;
                counts.d2 += usize::from(world.get::<Transform2D>(entity).is_some());
                counts.d3 += usize::from(world.get::<Transform3D>(entity).is_some());
                counts
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_dimension_is_counted_and_so_is_an_entity_with_no_transform() {
        let mut world = World::new();
        for _ in 0..2 {
            let e = world.spawn();
            world.insert(e, Replicated::default());
            world.insert(e, Transform2D::default());
        }
        let e = world.spawn();
        world.insert(e, Replicated::default());
        world.insert(e, Transform3D::default());
        let e = world.spawn();
        world.insert(e, Replicated::default());
        let unreplicated = world.spawn();
        world.insert(unreplicated, Transform3D::default());
        assert_eq!(
            ReplicatedCounts::of(&world),
            ReplicatedCounts {
                all: 4,
                d2: 2,
                d3: 1
            }
        );
    }
}
