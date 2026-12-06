//! Which colliders a query may find, in either dimension.

use fanalor_ecs::Entity;

use crate::CollisionLayers;

/// Which colliders a query is allowed to find.
///
/// One mask, not the pair a collider carries: a query is not a collider, it
/// has no layers of its own to be looked at, and only the caller's side of the
/// test exists. Unity's `LayerMask` argument and Rapier's `QueryFilter` are
/// the same one-sided shape. Shared by both dimensions' queries, as
/// [`CollisionLayers`] and [`Sensor`](crate::Sensor) are: what a filter says
/// does not depend on the geometry it is asked about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QueryFilter {
    /// Layers this query looks at. A collider is a candidate when it is on any
    /// of them.
    pub mask: u32,
    /// An entity the query ignores — the caster, almost always. A ground check
    /// that hits the character it started inside answers its own question.
    /// In 3D every collider of its compound is ignored with it: a character's
    /// model, a crate of several parts.
    pub exclude: Option<Entity>,
    /// Whether sensors are found. Off by default: a shot should not stop at a
    /// trigger volume, and a ground check should not stand on one.
    pub sensors: bool,
}

impl Default for QueryFilter {
    fn default() -> Self {
        Self {
            mask: CollisionLayers::ALL,
            exclude: None,
            sensors: false,
        }
    }
}

impl QueryFilter {
    /// Looks at everything solid.
    pub fn new() -> Self {
        Self::default()
    }

    /// Looks only at the layers in `mask`.
    pub const fn looking_at(mut self, mask: u32) -> Self {
        self.mask = mask;
        self
    }

    /// Ignores `entity`.
    pub const fn excluding(mut self, entity: Entity) -> Self {
        self.exclude = Some(entity);
        self
    }

    /// Finds sensors as well as solid colliders.
    pub const fn with_sensors(mut self) -> Self {
        self.sensors = true;
        self
    }

    /// Whether this query may find the collider on `entity`, which moves
    /// with `owner` (itself when it is no part of a compound), is on
    /// `layers` and is a sensor or not.
    pub fn admits(
        &self,
        entity: Entity,
        owner: Entity,
        layers: &CollisionLayers,
        sensor: bool,
    ) -> bool {
        if self
            .exclude
            .is_some_and(|out| out == entity || out == owner)
        {
            return false;
        }
        if sensor && !self.sensors {
            return false;
        }
        self.mask & layers.layers != 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fanalor_ecs::World;

    #[test]
    fn a_filter_leaves_out_the_excluded_compound_sensors_and_other_layers() {
        let mut world = World::new();
        let (body, part, other) = (world.spawn(), world.spawn(), world.spawn());
        let all = CollisionLayers::default();
        let filter = QueryFilter::new().excluding(body);
        assert!(!filter.admits(body, body, &all, false), "itself");
        assert!(!filter.admits(part, body, &all, false), "a part of it");
        assert!(filter.admits(other, other, &all, false));
        assert!(!filter.admits(other, other, &all, true), "a sensor");
        assert!(filter.with_sensors().admits(other, other, &all, true));
        let on_two = CollisionLayers {
            layers: 0b10,
            mask: CollisionLayers::ALL,
        };
        assert!(!QueryFilter::new()
            .looking_at(0b01)
            .admits(other, other, &on_two, false));
    }
}
