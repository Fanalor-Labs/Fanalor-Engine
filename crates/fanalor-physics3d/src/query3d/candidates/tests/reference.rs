//! What a gather is held to: the walk over every collider of the world
//! that it was up to 0.6.2, word for word but for the meshes no step has
//! built, which it then left out, and a switch that makes every query of
//! this thread run on it.

use std::cell::Cell;

use fanalor_ecs::World;
use fanalor_scene::{Collider3D, CollisionLayers, PhysicsMaterial, RigidBody3D, Sensor};
use parry3d::bounding_volume::{Aabb, BoundingVolume};

use crate::colliders::{owner, poses, Placed, ShapeCache};
use crate::query3d::{Poses3D, QueryFilter};
use crate::shape;

thread_local! {
    static ON: Cell<bool> = const { Cell::new(false) };
}

/// Whether this thread's queries walk the whole world.
pub(in super::super) fn on() -> bool {
    ON.get()
}

/// Runs `work` with every query on the walk over the whole world.
pub(super) fn walking<R>(work: impl FnOnce() -> R) -> R {
    ON.set(true);
    let result = work();
    ON.set(false);
    result
}

/// [`gather`], with each collider `past` names placed by it instead: at
/// the collider and world transform it records, or left out where it
/// records none (not there at that moment, or hidden). Everything else is
/// where it is now.
pub(in super::super) fn gather_among(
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
        let now = collider;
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
                // A mesh no step has built (decision d172), as it is now:
                // one of the past at another size stays unmet.
                None if now == collider
                    && poses(world, entity, owner)
                        .is_ok_and(|now| now.0.scale == transform.scale) =>
                {
                    match shapes.afresh(collider, transform.scale) {
                        Some(geometry) => geometry,
                        None => continue,
                    }
                }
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
