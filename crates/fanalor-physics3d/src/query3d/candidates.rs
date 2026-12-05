//! The colliders a query may find, placed where they are now.

use fanalor_ecs::World;
use fanalor_scene::{Collider3D, CollisionLayers, PhysicsMaterial, RigidBody3D, Sensor};
use parry3d::bounding_volume::{Aabb, BoundingVolume};

use crate::colliders::{owner, poses, Placed, ShapeCache};
use crate::shape;

use super::QueryFilter;

/// Every collider `filter` admits whose bounds meet `within` (all of them
/// without it), placed as a step would place it now: its pose composed
/// from the world, its geometry from `shapes` — or built here when the
/// last step kept none for it, a mesh aside (a query has no store to read
/// one from; the step that loads it builds it).
pub(crate) fn gather(
    world: &World,
    shapes: &ShapeCache,
    filter: &QueryFilter,
    within: Option<&Aabb>,
) -> Vec<Placed> {
    let mut found = Vec::new();
    for (entity, collider) in world.query::<Collider3D>() {
        let owner = owner::of(world, entity);
        let owner_or_self = owner.unwrap_or(entity);
        let sensor = world.get::<Sensor>(entity).is_some();
        let layers = world
            .get::<CollisionLayers>(entity)
            .or_else(|| world.get::<CollisionLayers>(owner_or_self))
            .copied()
            .unwrap_or_default();
        if !filter.admits(entity, owner_or_self, &layers, sensor) {
            continue;
        }
        let body = owner.and_then(|owner| world.get::<RigidBody3D>(owner));
        if collider.problem(body).is_some() {
            continue;
        }
        let Ok((transform, frame)) = poses(world, entity, owner) else {
            continue;
        };
        let geometry = match shapes.lookup(entity, collider, transform.scale) {
            Some(geometry) => geometry,
            None => match shape::build_unstored(&collider.shape, transform.scale) {
                Some(Ok(geometry)) => geometry,
                _ => continue,
            },
        };
        let pose = shape::pose(&transform, collider.offset);
        let aabb = geometry.compute_aabb(&pose);
        if within.is_some_and(|within| !aabb.intersects(within)) {
            continue;
        }
        let material = world
            .get::<PhysicsMaterial>(entity)
            .or_else(|| world.get::<PhysicsMaterial>(owner_or_self))
            .copied();
        found.push(Placed {
            entity,
            owner: owner_or_self,
            shape: geometry,
            local: frame.inv_mul(&pose),
            pose,
            frame,
            aabb,
            dynamic: body.is_some_and(|body| body.body_type == fanalor_scene::BodyType::Dynamic),
            sensor,
            layers,
            material,
            reach: 0.0,
        });
    }
    found
}
