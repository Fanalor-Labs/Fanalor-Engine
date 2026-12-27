//! The colliders a query may find, placed where they are now — or where
//! a table of past poses says they were (lag compensation, `rewind`).
//!
//! In two halves. The bounds kept beside the shapes say who is worth
//! looking at ([`ShapeCache::meeting`]), so a query costs what is near it;
//! then each of those is read from the world and placed as a step would
//! place it now ([`placed`]). Only the second half decides: a collider the
//! first names for nothing is left out by its exact bounds, and the order
//! is the world's own, as if every collider had been walked — which of two
//! equally near surfaces a query answers depends on it, and a server and a
//! predicting client have to agree.

use fanalor_ecs::{Entity, World};
use fanalor_scene::{BodyType, Collider3D, CollisionLayers, PhysicsMaterial, RigidBody3D, Sensor};
use parry3d::bounding_volume::{Aabb, BoundingVolume};

use crate::colliders::{owner, poses, Placed, ShapeCache};
use crate::shape;

use super::{Poses3D, QueryFilter};

/// Every collider `filter` admits whose bounds meet `within`, placed as a
/// step would place it now: its pose composed from the world, its geometry
/// from `shapes` ([`ShapeCache::geometry`]).
pub(crate) fn gather(
    world: &World,
    shapes: &ShapeCache,
    filter: &QueryFilter,
    within: &Aabb,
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
    within: &Aabb,
) -> Vec<Placed> {
    #[cfg(test)]
    if tests::reference::on() {
        return tests::reference::gather_among(world, shapes, past, filter, Some(within));
    }
    let mut near = shapes.meeting(world, within);
    // Kept by where they are now: any the table names may be here instead.
    if let Some(past) = past {
        near.extend(past.keys());
    }
    place_each(world, shapes, past, filter, Some(within), near)
}

/// Every collider that moves with `body`, wherever its layers and marks:
/// what the body's mass is summed over.
pub(crate) fn gather_body(world: &World, shapes: &ShapeCache, body: Entity) -> Vec<Placed> {
    #[cfg(test)]
    if tests::reference::on() {
        let every = QueryFilter::new();
        let mut placed = tests::reference::gather_among(world, shapes, None, &every, None);
        placed.retain(|placed| placed.owner == body);
        return placed;
    }
    let under = shapes.at_or_under(world, body);
    let mut placed = place_each(world, shapes, None, &QueryFilter::new(), None, under);
    placed.retain(|placed| placed.owner == body);
    placed
}

/// Those of `entities` with a collider that [`placed`] places, each once,
/// in the order the world stores their colliders.
fn place_each(
    world: &World,
    shapes: &ShapeCache,
    past: Option<&Poses3D>,
    filter: &QueryFilter,
    within: Option<&Aabb>,
    entities: Vec<Entity>,
) -> Vec<Placed> {
    let Some(colliders) = world.components::<Collider3D>() else {
        return Vec::new();
    };
    let mut order: Vec<usize> = Vec::with_capacity(entities.len());
    for entity in entities {
        order.extend(colliders.position(entity));
    }
    order.sort_unstable();
    order.dedup();
    let mut found = Vec::with_capacity(order.len());
    for position in order {
        let entity = colliders.entities()[position];
        if let Some(collider) = colliders.get(entity) {
            found.extend(placed(
                world, shapes, past, filter, within, entity, collider,
            ));
        }
    }
    found
}

/// `entity`'s `collider` as a query meets it, or `None` when it does not:
/// turned down by `filter`, refused by the step, hidden in `past`, or with
/// bounds outside `within`.
fn placed(
    world: &World,
    shapes: &ShapeCache,
    past: Option<&Poses3D>,
    filter: &QueryFilter,
    within: Option<&Aabb>,
    entity: Entity,
    collider: &Collider3D,
) -> Option<Placed> {
    let then = match past.and_then(|past| past.get(&entity)) {
        Some(None) => return None,
        Some(Some((collider, transform))) => Some((&**collider, *transform)),
        None => None,
    };
    let collider = then.map_or(collider, |(collider, _)| collider);
    let owner = owner::of(world, entity);
    let owner_or_self = owner.unwrap_or(entity);
    let sensor = world.get::<Sensor>(entity).is_some();
    let layers = world
        .get::<CollisionLayers>(entity)
        .or_else(|| world.get::<CollisionLayers>(owner_or_self))
        .copied()
        .unwrap_or_default();
    if !filter.admits(entity, owner_or_self, &layers, sensor) {
        return None;
    }
    let body = owner.and_then(|owner| world.get::<RigidBody3D>(owner));
    if collider.problem(body).is_some() {
        return None;
    }
    let (transform, frame) = match then {
        // The owner's frame then was not recorded; a query reads only
        // the collider's own pose.
        Some((_, then)) => (
            then,
            parry3d::math::Pose::from_parts(then.translation, then.rotation),
        ),
        None => poses(world, entity, owner).ok()?,
    };
    let shape = shapes.geometry(entity, collider, transform.scale)?;
    let pose = shape::pose(&transform, collider.offset);
    let aabb = shape.compute_aabb(&pose);
    if within.is_some_and(|within| !aabb.intersects(within)) {
        return None;
    }
    let material = world
        .get::<PhysicsMaterial>(entity)
        .or_else(|| world.get::<PhysicsMaterial>(owner_or_self))
        .copied();
    Some(Placed {
        entity,
        owner: owner_or_self,
        shape,
        local: frame.inv_mul(&pose),
        pose,
        frame,
        aabb,
        dynamic: body.is_some_and(|body| body.body_type == BodyType::Dynamic),
        sensor,
        layers,
        material,
        reach: 0.0,
    })
}

#[cfg(test)]
mod tests;
