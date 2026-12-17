//! A box moved along a direction against a mesh's triangles: how far it
//! goes before it first touches one.

use fanalor_render::glam::Vec3;
use fanalor_render::render3d::Aabb3;

use super::PlacedMesh3D;

/// How far a box may already reach into a triangle and still count as
/// touching it, metres: a box resting on a floor, rounded a hair into it,
/// is on it rather than through it.
pub const TOUCHING: f32 = 1.0e-4;

/// Below this the cosine between a triangle's normal and the motion is a
/// plane running along the motion — a wall a box drops beside — within
/// some 0.06°.
const ALONG: f32 = 1.0e-3;

/// How far `moving`, a box in the world, goes along `direction` (unit
/// length) before it first touches one of `placed`'s triangles, within
/// `max` metres; `None` when it touches none on the way.
///
/// What the box already cuts into (deeper than [`TOUCHING`]) is not in
/// the way — a box half sunk in a floor falls through it to the next one
/// below: what it touches first is what it is clear of now. Nor is a
/// triangle whose plane runs along the motion and through the box: a box
/// straddling a wall slides down along it rather than catching on the
/// edge between two of its triangles. A plane the box crosses at an
/// angle does stop it — a box over a roof's ridge or a ramp's top edge
/// lands on them, though the faces' planes reach up through it. A box of
/// no size is a point swept as a ray.
pub fn sweep(placed: &PlacedMesh3D<'_>, moving: &Aabb3, direction: Vec3, max: f32) -> Option<f32> {
    if placed.collapsed()
        || !moving.is_finite()
        || !direction.is_finite()
        || max.is_nan()
        || max < 0.0
    {
        return None;
    }
    let direction = direction.try_normalize()?;
    let swept = Aabb3::new(
        moving.min.min(moving.min + direction * max),
        moving.max.max(moving.max + direction * max),
    );
    if !overlaps(&swept, &placed.world_bounds()) {
        return None;
    }
    let center = moving.center();
    let half = moving.half_extents();
    let mut first: Option<f32> = None;
    for corners in placed.world_triangles() {
        let Some(around) = Aabb3::from_points(corners) else {
            continue;
        };
        if !overlaps(&swept, &around) {
            continue;
        }
        let limit = first.unwrap_or(max);
        if let Some(t) = triangle(center, half, direction, corners, limit) {
            first = Some(t);
        }
    }
    first
}

/// Whether two boxes share a point.
fn overlaps(a: &Aabb3, b: &Aabb3) -> bool {
    a.min.cmple(b.max).all() && b.min.cmple(a.max).all()
}

/// When a box of `half` extents about `center`, moving along `direction`,
/// first touches the triangle `corners`: the latest time any separating
/// axis stops separating them, if it comes before every axis separates
/// them again. Between 0 (less [`TOUCHING`], counted as 0) and `max`.
fn triangle(
    center: Vec3,
    half: Vec3,
    direction: Vec3,
    corners: [Vec3; 3],
    max: f32,
) -> Option<f32> {
    let edges = [
        corners[1] - corners[0],
        corners[2] - corners[1],
        corners[0] - corners[2],
    ];
    // The triangle's plane along the motion and through the box: not in
    // the way (see `sweep`). One at an angle to the motion is: the box
    // already cutting the triangle itself is what `enter < -TOUCHING`
    // below leaves out.
    if let Some(normal) = edges[0].cross(edges[1]).try_normalize() {
        let off = (center - corners[0]).dot(normal);
        let reach = half.dot(normal.abs());
        let along = normal.dot(direction).abs() <= ALONG;
        if along && off - reach < -TOUCHING && off + reach > TOUCHING {
            return None;
        }
    }
    let mut axes: [Vec3; 13] = [Vec3::ZERO; 13];
    axes[0] = Vec3::X;
    axes[1] = Vec3::Y;
    axes[2] = Vec3::Z;
    axes[3] = edges[0].cross(edges[1]);
    let mut n = 4;
    for unit in [Vec3::X, Vec3::Y, Vec3::Z] {
        for edge in edges {
            axes[n] = unit.cross(edge);
            n += 1;
        }
    }
    let (mut enter, mut exit) = (f32::NEG_INFINITY, f32::INFINITY);
    for axis in axes {
        // A degenerate axis (a sliver's normal, an edge along a box axis)
        // separates nothing: another axis covers it.
        let Some(axis) = axis.try_normalize() else {
            continue;
        };
        let reach = half.dot(axis.abs());
        let c = center.dot(axis);
        let (box_lo, box_hi) = (c - reach, c + reach);
        let along = corners.map(|p| p.dot(axis));
        let tri_lo = along[0].min(along[1]).min(along[2]);
        let tri_hi = along[0].max(along[1]).max(along[2]);
        let speed = direction.dot(axis);
        if speed.abs() <= 1.0e-7 {
            // Not moving across this axis: apart on it, apart for good.
            if box_hi < tri_lo || tri_hi < box_lo {
                return None;
            }
            continue;
        }
        // Overlapping while tri_lo ≤ box_hi + speed·t and box_lo + speed·t ≤ tri_hi.
        let (a, b) = ((tri_lo - box_hi) / speed, (tri_hi - box_lo) / speed);
        enter = enter.max(a.min(b));
        exit = exit.min(a.max(b));
        if enter > exit {
            return None;
        }
    }
    if enter < -TOUCHING || enter > max {
        return None;
    }
    Some(enter.max(0.0))
}
