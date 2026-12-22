//! Shape casts: the first surface a shape meets when moved.
//!
//! parry's time of impact (`cast_shapes`, GJK's directional distance) per
//! convex piece — a primitive, a hull, or one triangle of a mesh, found
//! through the mesh's BVH — with 2D's rule that **touching is not
//! hitting**: a shape touching a piece and moving along it or away does
//! not hit it. Without it a slide along a floor reads as pressing into it
//! and sticks; and it has to be per piece, because a mesh's floor and wall
//! are one collider, and a touch of the floor must not hide the wall.

use fanalor_ecs::{Entity, World};
use fanalor_render::glam::Vec3;
use fanalor_scene::{ColliderShape3D, Transform3D};
use parry3d::bounding_volume::{Aabb, BoundingVolume};
use parry3d::math::Pose;
use parry3d::query::{self, ShapeCastOptions};
use parry3d::shape::{Shape, SharedShape};

use super::{gather, QueryFilter};
use crate::colliders::Placed;
use crate::{shape, PhysicsWorld3D};

mod rounded;

/// A motion whose part into a surface is less than this share of its
/// length is parallel to it: rounding in a slide along a surface must not
/// read as pressing into it.
const PARALLEL: f32 = 1e-4;

/// Closer than this, in metres, two shapes touch; deeper, they overlap.
/// A tenth of a millimetre: f32 rounding a hundred metres from the origin
/// is a hundredth of that.
pub(crate) const TOUCH: f32 = 1e-4;

/// How far apart, in metres, a touch's normal is measured: see [`settled`].
const SETTLE: f32 = 1e-2;

/// The first collider a moved shape meets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShapeHit3D {
    /// The collider met.
    pub entity: Entity,
    /// What it moves with: its compound's body, or itself when static.
    pub body: Entity,
    /// How much of the motion is free: `0` touches at once, `1` at the end.
    pub fraction: f32,
    /// `fraction` of the motion's length, in metres.
    pub distance: f32,
    /// Where they meet, on the collider's surface, in the world.
    pub point: Vec3,
    /// The surface's normal where they meet, unit length, pushing the cast
    /// shape away.
    pub normal: Vec3,
    /// How far the shape already overlapped the collider where it started,
    /// along `normal`; zero for a shape that started clear. A cast from
    /// inside hits at fraction zero, as a ray from inside does.
    pub depth: f32,
}

/// The nearest collider `shape`, placed at `at` (its scale applied, no
/// offset), meets while moved by `motion`.
///
/// A shape already overlapping something hits it at fraction zero with the
/// overlap's normal and `depth`, so a mover can push out; one merely
/// touching is met only when the motion goes into it. A shape that cannot
/// be built (degenerate, or a mesh, which a query has no store to read) or
/// a motion that is not finite finds nothing; a motion of no length finds
/// only overlaps.
pub fn shape_cast(
    world: &World,
    physics: &PhysicsWorld3D,
    shape: &ColliderShape3D,
    at: &Transform3D,
    motion: Vec3,
    filter: QueryFilter,
) -> Option<ShapeHit3D> {
    if !motion.is_finite() {
        return None;
    }
    let (query, pose) = query_shape(shape, at)?;
    let bounds = swept(&*query, &pose, motion, TOUCH);
    let candidates = gather(world, physics.shapes(), &filter, Some(&bounds));
    cast_among(&candidates, &*query, &pose, motion)
}

/// The geometry of a query's `shape` at `at`, or `None` (said at debug
/// level) when it cannot be built.
pub(crate) fn query_shape(
    shape: &ColliderShape3D,
    at: &Transform3D,
) -> Option<(SharedShape, Pose)> {
    if !(at.translation.is_finite() && at.rotation.is_finite()) {
        return None;
    }
    match shape::build_unstored(shape, at.scale) {
        Some(Ok(query)) => Some((
            query,
            Pose::from_parts(at.translation, at.rotation.normalize()),
        )),
        Some(Err(why)) => {
            log::debug!("a query's shape cannot be built: {why}");
            None
        }
        None => {
            log::debug!("a query's shape cannot be a mesh: it has no store to read one from");
            None
        }
    }
}

/// The bounds `shape` at `pose` covers moved by `motion`, grown by `by`.
pub(crate) fn swept(shape: &dyn Shape, pose: &Pose, motion: Vec3, by: f32) -> Aabb {
    let start = shape.compute_aabb(pose);
    let end = Aabb::new(start.mins + motion, start.maxs + motion);
    start.merged(&end).loosened(by)
}

/// The nearest of `candidates` that `shape` at `at` meets moved by
/// `motion`: [`shape_cast`] over colliders already gathered, as a
/// character's move or a camera arm casts many times among the same few.
pub(crate) fn cast_among(
    candidates: &[Placed],
    shape: &dyn Shape,
    at: &Pose,
    motion: Vec3,
) -> Option<ShapeHit3D> {
    cast_where(candidates, shape, at, motion, |_| true)
}

/// [`cast_among`], finding only the hits `admit` takes, piece by piece:
/// the nearest of those, where an overlap it turns down — a wall in a
/// character's skin when only a floor will do — hides nothing behind it.
pub(crate) fn cast_where(
    candidates: &[Placed],
    shape: &dyn Shape,
    at: &Pose,
    motion: Vec3,
    mut admit: impl FnMut(&ShapeHit3D) -> bool,
) -> Option<ShapeHit3D> {
    if !motion.is_finite() {
        return None;
    }
    let reach = swept(shape, at, motion, TOUCH);
    let mut nearest: Option<ShapeHit3D> = None;
    let mut keep = |placed: &Placed, piece: Piece| {
        let better = nearest.is_none_or(|best| {
            piece.fraction < best.fraction
                || (piece.fraction == best.fraction && piece.depth > best.depth)
        });
        if !better {
            return;
        }
        let hit = ShapeHit3D {
            entity: placed.entity,
            body: placed.owner,
            fraction: piece.fraction,
            distance: piece.fraction * motion.length(),
            point: piece.point,
            normal: piece.normal,
            depth: piece.depth,
        };
        if admit(&hit) {
            nearest = Some(hit);
        }
    };
    for placed in candidates {
        if !placed.aabb.intersects(&reach) {
            continue;
        }
        if let Some(mesh) = placed.shape.as_trimesh() {
            // The triangles the move can reach, found in the mesh's frame.
            let local = reach.transform_by(&placed.pose.inverse());
            for index in mesh.bvh().intersect_aabb(&local) {
                let triangle = mesh.triangle(index);
                if let Some(piece) = piece(shape, at, motion, &triangle, &placed.pose) {
                    keep(placed, piece);
                }
            }
        } else if let Some(piece) = piece(shape, at, motion, &*placed.shape, &placed.pose) {
            keep(placed, piece);
        }
    }
    nearest
}

/// Where a cast meets one convex piece.
#[derive(Debug, Clone, Copy)]
struct Piece {
    fraction: f32,
    point: Vec3,
    normal: Vec3,
    depth: f32,
}

/// The surface normal where `shape` at `at` touches `other` (`dist` apart,
/// below zero for an overlap), `estimate` the normal found there.
///
/// GJK's normal is only as good as the distance it measures: at a touch, a
/// rounded shape on a flat face gets one leaning by up to 6°, and a
/// character walking a flat floor is launched off it. So it is measured
/// again with the shape backed off along `estimate` to `SETTLE` apart, where
/// it converges — an estimate leaning by that much still backs it off. A
/// deeper overlap is left to EPA, whose normal is good.
fn settled(
    shape: &dyn Shape,
    at: &Pose,
    other: &dyn Shape,
    pose: &Pose,
    estimate: Vec3,
    dist: f32,
) -> Vec3 {
    if !(-SETTLE..=SETTLE).contains(&dist) {
        return estimate;
    }
    // A rounded shape is its core grown by a margin: measured from the
    // core, the shapes are a margin apart, where GJK is good once that is
    // `SETTLE` or more.
    if let Some((core, margin)) = rounded::core(shape) {
        let reach = margin + 2.0 * SETTLE;
        if let Ok(Some(contact)) = query::contact(at, core, pose, other, reach) {
            if contact.dist >= SETTLE {
                return (-contact.normal1).try_normalize().unwrap_or(estimate);
            }
        }
    }
    let back = Pose::from_parts(at.translation + estimate * (SETTLE - dist), at.rotation);
    match query::contact(&back, shape, pose, other, 4.0 * SETTLE) {
        Ok(Some(contact)) if contact.dist > 0.0 => {
            (-contact.normal1).try_normalize().unwrap_or(estimate)
        }
        _ => estimate,
    }
}

/// Where `shape` at `at`, moved by `motion`, first meets the convex
/// `other` at `pose`: at once if it overlaps it or touches it moving in,
/// never if it touches it moving along or away, else where parry's time of
/// impact says.
fn piece(
    shape: &dyn Shape,
    at: &Pose,
    motion: Vec3,
    other: &dyn Shape,
    pose: &Pose,
) -> Option<Piece> {
    let length = motion.length();
    // From the shape's core: EPA on a whole shape a hair inside a box can
    // answer the box's far face (`rounded`).
    if let Some(contact) = rounded::contact(at, shape, pose, other, TOUCH) {
        // `normal1` faces from the cast shape to the other: the surface's
        // normal, pushing the shape away, is its reverse.
        let normal = (-contact.normal1).try_normalize()?;
        let normal = settled(shape, at, other, pose, normal, contact.dist);
        if contact.dist < -TOUCH {
            return Some(Piece {
                fraction: 0.0,
                point: contact.point2,
                normal,
                depth: -contact.dist,
            });
        }
        // Touching: met only when the motion goes into it.
        return (motion.dot(normal) < -PARALLEL * length).then_some(Piece {
            fraction: 0.0,
            point: contact.point2,
            normal,
            depth: 0.0,
        });
    }
    if length <= 0.0 {
        return None;
    }
    let options = ShapeCastOptions {
        max_time_of_impact: 1.0,
        target_distance: 0.0,
        stop_at_penetration: false,
        compute_impact_geometry_on_penetration: true,
    };
    let hit = query::cast_shapes(at, motion, shape, pose, Vec3::ZERO, other, options)
        .ok()
        .flatten()?;
    let fraction = hit.time_of_impact;
    if !(0.0..=1.0).contains(&fraction) {
        return None;
    }
    let normal = (-(at.rotation * hit.normal1)).try_normalize()?;
    // GJK's witness wanders across a flat face by millimetres; the closest
    // points where the shapes meet are exact.
    let met = Pose::from_parts(at.translation + motion * fraction, at.rotation);
    let normal = settled(shape, &met, other, pose, normal, 0.0);
    let point = match rounded::contact(&met, shape, pose, other, 2.0 * TOUCH) {
        Some(contact) => contact.point2,
        None => pose * hit.witness2,
    };
    Some(Piece {
        fraction,
        point,
        normal,
        depth: 0.0,
    })
}
