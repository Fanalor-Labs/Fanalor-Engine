//! Asking the 3D world a question without touching it.
//!
//! A step reports what collided; a query answers what *would*: the first
//! surface along a ray ([`ray`]), the first a shape meets when moved
//! ([`shape_cast`]), everything a shape overlaps ([`overlap`]) — and what
//! a body weighs ([`mass()`]). Unity's
//! `Physics.Raycast` / `SphereCast` / `OverlapBox`, Godot's
//! `PhysicsDirectSpaceState3D`, Rapier's `QueryPipeline` — and 2D's
//! `fanalor_physics2d::query2d`, whose shape and [`QueryFilter`] these share.
//!
//! **Live poses, kept geometry.** Each query reads every collider's pose
//! from the `World` as it is now — a platform the fixed tick just moved is
//! met where it is — and its geometry from the [`PhysicsWorld3D`]'s shape
//! cache, built by the last step (a hull is a quickhull, a mesh a BVH: too
//! dear to build per question). A collider added since is built on the
//! spot, but a model's mesh collider has to wait for the step that loads
//! it. Everything the step leaves out — a refused transform, a mesh on a
//! dynamic body — a query leaves out too.
//!
//! **What is near, not what there is.** A query looks at the colliders
//! whose bounds it meets, found in a tree the queries themselves keep up to
//! date with what was written to the world since the last one — so it
//! costs what is around it, and a level can hold as much as it likes
//! (docs/decisions/d165-a-query-looks-only-at-the-colliders-near-it.md).
//!
//! **Hits name the collider and its body**: `entity` is the collider met,
//! `body` what it moves with (its compound's body, or itself when static),
//! which is what a game usually wants to damage or push. Excluding a body
//! excludes its whole compound.
//!
//! [`SpringArm`] is the cast a `CameraFollow3D`'s arm makes, handed to
//! `fanalor_scene::camera_rig::update_3d`.
//!
//! [`PhysicsWorld3D`]: crate::PhysicsWorld3D

mod arm;
mod candidates;
mod cast;
mod mass;
mod poses;
mod ray;

pub use arm::SpringArm;
pub use cast::{shape_cast, ShapeHit3D};
pub use fanalor_scene::QueryFilter;
pub use mass::mass;
pub(crate) use ray::ray_among;
pub use ray::{ray, ray_from_outside, RayHit3D};

pub(crate) use candidates::{gather, gather_among, gather_body};
pub(crate) use cast::{cast_among, cast_where, query_shape, swept, TOUCH};
pub(crate) use poses::Poses3D;

use fanalor_ecs::{Entity, World};
use fanalor_scene::{ColliderShape3D, Transform3D};
use parry3d::query::{DefaultQueryDispatcher, QueryDispatcher};

use crate::PhysicsWorld3D;

/// Every collider `shape`, placed at `at` (its scale applied), overlaps,
/// in no particular order — the colliders, not their bodies, each once.
///
/// Exact: the shapes, not their bounds, so a turned crate whose bounds
/// cover the query but whose body does not is not reported. A shape that
/// cannot be built (a degenerate size, a mesh, which a query has no store
/// to read) finds nothing, said at debug level.
pub fn overlap(
    world: &World,
    physics: &PhysicsWorld3D,
    shape: &ColliderShape3D,
    at: &Transform3D,
    filter: QueryFilter,
) -> Vec<Entity> {
    let Some((query, pose)) = cast::query_shape(shape, at) else {
        return Vec::new();
    };
    let bounds = query.compute_aabb(&pose);
    overlap_among(
        gather(world, physics.shapes(), &filter, &bounds),
        &*query,
        &pose,
    )
}

/// [`overlap`] among colliders already gathered.
pub(crate) fn overlap_among(
    candidates: Vec<crate::colliders::Placed>,
    query: &dyn parry3d::shape::Shape,
    pose: &parry3d::math::Pose,
) -> Vec<Entity> {
    candidates
        .into_iter()
        .filter(|placed| {
            let pos12 = pose.inv_mul(&placed.pose);
            DefaultQueryDispatcher
                .intersection_test(&pos12, query, &*placed.shape)
                .is_ok_and(|found| found.intersecting)
        })
        .map(|placed| placed.entity)
        .collect()
}

#[cfg(test)]
mod tests;
