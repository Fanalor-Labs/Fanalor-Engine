//! Rays: the nearest surface along a line.

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec3;
use parry3d::bounding_volume::Aabb;
use parry3d::query::Ray;

use super::{gather, QueryFilter};
use crate::colliders::Placed;
use crate::PhysicsWorld3D;

/// Where a ray met a collider.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RayHit3D {
    /// The collider hit.
    pub entity: Entity,
    /// What it moves with: its compound's body, or itself when static.
    pub body: Entity,
    /// Where the ray met the surface, in world space.
    pub point: Vec3,
    /// The surface normal there, unit length, facing back along the ray —
    /// the reverse of the ray's own direction when it started inside.
    pub normal: Vec3,
    /// How far along the ray the hit is, in metres.
    pub distance: f32,
}

/// The nearest collider a ray from `origin` along `direction`, `max`
/// metres long, meets — `None` if none.
///
/// `direction` need not be normalised. One of no length, or a `max` that
/// is not above zero, finds nothing rather than dividing by it. A ray that
/// starts *inside* a solid shape hits it at distance zero, the ray
/// reversed as the normal, as 2D's does: a ground check begun a hair
/// inside the floor must not say the character is in the air. A triangle
/// mesh is a surface with no inside, met from either side.
pub fn ray(
    world: &World,
    physics: &PhysicsWorld3D,
    origin: Vec3,
    direction: Vec3,
    max: f32,
    filter: QueryFilter,
) -> Option<RayHit3D> {
    cast(world, physics, origin, direction, max, filter, Inside::Met)
}

/// [`ray`], but a solid shape the ray starts inside is passed out of
/// rather than met at distance zero — Godot's `hit_from_inside = false`,
/// Unity's raycasts: what a pointer casts from an eye inside its own
/// character's capsule (stage 178). A triangle mesh, which has no inside,
/// is not met where the ray starts on it either.
pub fn ray_from_outside(
    world: &World,
    physics: &PhysicsWorld3D,
    origin: Vec3,
    direction: Vec3,
    max: f32,
    filter: QueryFilter,
) -> Option<RayHit3D> {
    cast(
        world,
        physics,
        origin,
        direction,
        max,
        filter,
        Inside::Passed,
    )
}

/// [`ray`]'s and [`ray_from_outside`]'s work.
fn cast(
    world: &World,
    physics: &PhysicsWorld3D,
    origin: Vec3,
    direction: Vec3,
    max: f32,
    filter: QueryFilter,
    inside: Inside,
) -> Option<RayHit3D> {
    let direction = direction.try_normalize()?;
    if !origin.is_finite() || max.is_nan() || max <= 0.0 {
        return None;
    }
    // A ray of no end is bounded by its span of the world all the same.
    let end = origin + direction * max.min(1.0e6);
    let bounds = Aabb::new(origin.min(end), origin.max(end));
    nearest_hit(
        &gather(world, physics.shapes(), &filter, Some(&bounds)),
        origin,
        direction,
        max,
        inside,
    )
}

/// What a ray does with a solid shape it starts inside.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Inside {
    /// Meets it at once, at distance zero.
    Met,
    /// Passes out of it, meeting it nowhere.
    Passed,
}

/// [`ray`] among colliders already gathered, `direction` unit length.
pub(crate) fn ray_among(
    candidates: &[Placed],
    origin: Vec3,
    direction: Vec3,
    max: f32,
) -> Option<RayHit3D> {
    nearest_hit(candidates, origin, direction, max, Inside::Met)
}

/// The nearest of `candidates` the ray meets, a shape it starts inside
/// met or passed as `inside` says.
fn nearest_hit(
    candidates: &[Placed],
    origin: Vec3,
    direction: Vec3,
    max: f32,
    inside: Inside,
) -> Option<RayHit3D> {
    let line = Ray::new(origin, direction);
    let mut nearest: Option<RayHit3D> = None;
    for placed in candidates {
        let Some(hit) = placed
            .shape
            .cast_ray_and_get_normal(&placed.pose, &line, max, true)
        else {
            continue;
        };
        let distance = hit.time_of_impact;
        let normal = hit.normal.try_normalize().unwrap_or(-direction);
        if !distance.is_finite() || nearest.is_some_and(|best| best.distance <= distance) {
            continue;
        }
        if inside == Inside::Passed && distance <= 0.0 {
            continue;
        }
        // From either side of a mesh's triangle: it faces the ray.
        let normal = if normal.dot(direction) > 0.0 && distance > 0.0 {
            -normal
        } else {
            normal
        };
        nearest = Some(RayHit3D {
            entity: placed.entity,
            body: placed.owner,
            point: origin + direction * distance,
            normal,
            distance,
        });
    }
    nearest
}
