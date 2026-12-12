//! Box against box: the separating axis, then clipping one face to the other.
//!
//! This is the pair that needs two contact points. A box resting on a floor
//! touches it along a whole face, and a solver given the single deepest point
//! corrects one corner per step and rocks the box forever. Clipping the
//! incident face against the reference face is what produces the second point.
//!
//! The algorithm is Box2D v3's `b2CollidePolygons`, over four vertices instead
//! of a general polygon: find the axis of least penetration over both boxes'
//! face normals, pick a reference face, clip, and keep what is still below the
//! face. Written against a vertex list rather than half extents, so the convex
//! polygon of a later stage is a different caller, not a different algorithm.

use fanalor_render::glam::Vec2;

use super::proximity::{near_boxes, Proximity};
use super::{Manifold, ManifoldPoint, Shape};

/// How much better B's axis must be before it becomes the reference.
///
/// Box2D's `0.1 · linear_slop`, and the reason is warm starting: two axes that
/// separate by the same amount let the reference flip between steps on a
/// resting box, which changes every point id and throws away every impulse the
/// contact had accumulated. A hair of hysteresis keeps the choice made.
const FLIP_BIAS: f32 = 5e-4;

/// Below this an interval is too short to interpolate along.
const EPSILON: f32 = 1e-9;

pub(super) fn box_box(a: Shape<'_>, b: Shape<'_>) -> Option<Manifold> {
    match box_box_within(a, b, 0.0) {
        Proximity::Overlap(manifold) => Some(manifold),
        Proximity::Near(_) | Proximity::Apart => None,
    }
}

/// [`box_box`], and for two boxes that do not overlap whether they are
/// within `margin` (zero or more) of each other — one pass over the corners
/// and face axes for both answers, since the axes that find no overlap are
/// most of the distance test.
pub(super) fn box_box_within(a: Shape<'_>, b: Shape<'_>, margin: f32) -> Proximity {
    let corners_a = a.0.corners(a.1);
    let corners_b = b.0.corners(b.1);

    // Separating axis: only the two boxes' own face normals can separate them,
    // so eight half-tests, of which four are each box's mirrored faces. An
    // axis separating them by `margin` separates them at least that far
    // everywhere.
    let (edge_a, separation_a) = max_separation(&corners_a, &corners_b);
    if separation_a >= margin {
        return Proximity::Apart;
    }
    let (edge_b, separation_b) = max_separation(&corners_b, &corners_a);
    if separation_b >= margin {
        return Proximity::Apart;
    }
    if separation_a >= 0.0 || separation_b >= 0.0 {
        let best_a = (edge_a, separation_a);
        let best_b = (edge_b, separation_b);
        return near_boxes(&corners_a, &corners_b, best_a, best_b, margin)
            .map_or(Proximity::Apart, Proximity::Near);
    }

    let flip = separation_b > separation_a + FLIP_BIAS;
    let (reference, incident, reference_edge) = if flip {
        (&corners_b, &corners_a, edge_b)
    } else {
        (&corners_a, &corners_b, edge_a)
    };

    Proximity::Overlap(clip(reference, incident, reference_edge, flip))
}

/// The best separating axis among `reference`'s faces, as `(edge, separation)`.
///
/// Negative while the boxes overlap. The edge is the one whose outward normal
/// leaves the least overlap — the direction that separates them soonest, which
/// is the face a body should slide off rather than be pushed through.
fn max_separation(reference: &[Vec2; 4], incident: &[Vec2; 4]) -> (usize, f32) {
    let mut best_edge = 0;
    let mut best = f32::NEG_INFINITY;

    for edge in 0..4 {
        let normal = edge_normal(reference, edge);
        let separation = incident
            .iter()
            .map(|corner| normal.dot(*corner - reference[edge]))
            .fold(f32::INFINITY, f32::min);

        if separation > best {
            best = separation;
            best_edge = edge;
        }
    }

    (best_edge, best)
}

/// The outward unit normal of the edge leaving corner `edge`.
///
/// The corners wind counter-clockwise, so the outward normal of `p → q` is
/// `(d.y, -d.x)`. A zero-length edge cannot happen for a collider that passed
/// `is_degenerate`, and `normalize_or_zero` keeps it a zero rather than a NaN
/// if one ever does.
fn edge_normal(polygon: &[Vec2; 4], edge: usize) -> Vec2 {
    let direction = polygon[(edge + 1) % 4] - polygon[edge];
    Vec2::new(direction.y, -direction.x).normalize_or_zero()
}

/// The incident face: the one most opposed to the reference normal.
fn incident_edge(incident: &[Vec2; 4], reference_normal: Vec2) -> usize {
    let mut best_edge = 0;
    let mut best = f32::INFINITY;

    for edge in 0..4 {
        let alignment = edge_normal(incident, edge).dot(reference_normal);
        if alignment < best {
            best = alignment;
            best_edge = edge;
        }
    }

    best_edge
}

/// Clips the incident face to the reference face's side planes.
fn clip(
    reference: &[Vec2; 4],
    incident: &[Vec2; 4],
    reference_edge: usize,
    flip: bool,
) -> Manifold {
    let normal = edge_normal(reference, reference_edge);
    let (i11, i12) = (reference_edge, (reference_edge + 1) % 4);
    let (v11, v12) = (reference[i11], reference[i12]);

    let incident_edge = incident_edge(incident, normal);
    let (i21, i22) = (incident_edge, (incident_edge + 1) % 4);
    let (v21, v22) = (incident[i21], incident[i22]);

    // Along the reference face. The incident face runs the other way, which is
    // why `v22` is the lower end and `v21` the upper one.
    let tangent = Vec2::new(-normal.y, normal.x);
    let (lower1, upper1) = (0.0, tangent.dot(v12 - v11));
    let lower2 = tangent.dot(v22 - v11);
    let upper2 = tangent.dot(v21 - v11);
    let span = upper2 - lower2;

    let lower = if lower2 < lower1 && span > EPSILON {
        v22.lerp(v21, (lower1 - lower2) / span)
    } else {
        v22
    };
    let upper = if upper2 > upper1 && span > EPSILON {
        v22.lerp(v21, (upper1 - lower2) / span)
    } else {
        v21
    };

    // An id names the pair of features that produced the point: the reference
    // corner that cut it and the incident corner it came from. Built after the
    // flip, so the same physical corner keeps its id whichever box was the
    // reference and warm starting survives the swap.
    let ids = if flip {
        [make_id(i22, i11), make_id(i21, i12)]
    } else {
        [make_id(i11, i22), make_id(i12, i21)]
    };

    let candidates = [
        ManifoldPoint {
            point: lower,
            separation: normal.dot(lower - v11),
            id: ids[0],
        },
        ManifoldPoint {
            point: upper,
            separation: normal.dot(upper - v11),
            id: ids[1],
        },
    ];

    let touching: Vec<ManifoldPoint> = candidates
        .iter()
        .copied()
        .filter(|point| point.separation < 0.0)
        .collect();

    // The separating axis said these boxes overlap, so the manifold must have
    // a point even when clipping leaves both ends of the incident face outside
    // — a corner contact caught between the two side planes. The deeper end is
    // then the contact, and its separation is a hair above zero, which the
    // solver already treats as a contact about to close.
    let points = if touching.is_empty() {
        let deeper = if candidates[0].separation <= candidates[1].separation {
            candidates[0]
        } else {
            candidates[1]
        };
        vec![deeper]
    } else {
        touching
    };

    // Our normal pushes `a` away from `b`. A reference face on `a` has its
    // outward normal pointing at `b`, so that case is the one that flips.
    Manifold::new(if flip { normal } else { -normal }, &points)
}

/// Two feature indices packed into one id, as Box2D's `B2_MAKE_ID` does.
fn make_id(reference_corner: usize, incident_corner: usize) -> u16 {
    ((reference_corner as u16) << 8) | incident_corner as u16
}

#[cfg(test)]
mod tests;
