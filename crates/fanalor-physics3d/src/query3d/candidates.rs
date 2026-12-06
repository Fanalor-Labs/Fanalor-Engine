//! The colliders a query may find, placed where they are now — or where
//! a table of past poses says they were (lag compensation, `rewind`).

use fanalor_ecs::World;
use fanalor_scene::{Collider3D, CollisionLayers, PhysicsMaterial, RigidBody3D, Sensor};
use parry3d::bounding_volume::{Aabb, BoundingVolume};

use crate::colliders::{owner, poses, Placed, ShapeCache};
use crate::shape;

use super::{Poses3D, QueryFilter};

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
    gather_among(world, shapes, None, filter, within)
}

/// [`gather`], with each collider `past` names placed by it instead: at
/// the collider and world transform it records, or left out where it
/// records none (not there at that moment, or hidden). Everything else is
/// where it is now.
pub(crate) fn gather_among(
    world: &World,
    shapes: &ShapeCache,
    past: Option<&Poses3D>,
    filter: &QueryFilter,
    within: Option<&Aabb>,
) -> Vec<Placed> {
    let mut found = Vec::new();
    for (entity, collider) in world.query::<Collider3D>() {
        let then = past.and_then(|past| past.get(&entity));
        if let Some(None) = then {
            continue;
        }
        let collider = match then {
            Some(Some((collider, _))) => &**collider,
            _ => collider,
        };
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
        let (transform, frame) = match then {
            // The owner's frame then was not recorded; a query reads only
            // the collider's own pose.
            Some(Some((_, then))) => (
                *then,
                parry3d::math::Pose::from_parts(then.translation, then.rotation),
            ),
            _ => match poses(world, entity, owner) {
                Ok(poses) => poses,
                Err(_) => continue,
            },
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
