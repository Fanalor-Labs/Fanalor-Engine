//! How close two shapes are: overlapping, within a distance, or apart.
//!
//! What the step asks of every pair the broad phase finds: the overlap to
//! solve, or, for a solid pair that does not overlap, whether it is close
//! enough to touch (`SolverParams::touching_distance`). The second answer is
//! a yes and a direction, never a manifold — nothing solves a near pair — so
//! the common pairs skip [`speculative`]'s two hulls and general
//! separating-axis test for a closed form each: circles by their centre
//! distance, a box and a circle by the clamp `box_circle` uses, and two boxes
//! inside the box–box test itself, which has already measured the face axes
//! that decide most pairs. The rest go through `speculative`, which gives
//! the same answer for every pair, slower.

use fanalor_render::glam::Vec2;
use fanalor_scene::Collider2D;

use super::box_box::box_box_within;
use super::{manifold, speculative, Manifold, Shape, EPSILON, FALLBACK_NORMAL};

/// How close two shapes are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Proximity {
    /// They overlap: [`manifold`]'s answer.
    Overlap(Manifold),
    /// Apart, but by less than the margin asked about: the unit normal their
    /// contact would have, pushing `a` away from `b` — the line between the
    /// closest points, or the face normal when those coincide.
    Near(Vec2),
    /// Neither, or either shape has no area.
    Apart,
}

/// Whether `a` and `b` overlap, are apart by less than `margin`, or neither.
///
/// [`Proximity::Overlap`] exactly when [`manifold`] is `Some`, with the same
/// manifold, bit for bit; [`Proximity::Near`] for the other pairs
/// `speculative(a, b, margin)` finds. A margin that is no distance — zero,
/// negative or NaN — finds no near pairs.
pub(crate) fn proximity(a: Shape<'_>, b: Shape<'_>, margin: f32) -> Proximity {
    if a.0.is_degenerate(a.1) || b.0.is_degenerate(b.1) {
        return Proximity::Apart;
    }
    // `>` is false for NaN, so a NaN margin is none.
    let margin = if margin > 0.0 { margin } else { 0.0 };
    if let (Collider2D::Box { .. }, Collider2D::Box { .. }) = (a.0, b.0) {
        return box_box_within(a, b, margin);
    }
    if let Some(overlap) = manifold(a, b) {
        return Proximity::Overlap(overlap);
    }
    if margin == 0.0 {
        return Proximity::Apart;
    }
    let near = match (a.0, b.0) {
        (Collider2D::Circle { .. }, Collider2D::Circle { .. }) => circle_circle(a, b, margin),
        (Collider2D::Box { .. }, Collider2D::Circle { .. }) => box_circle(a, b, margin),
        (Collider2D::Circle { .. }, Collider2D::Box { .. }) => {
            box_circle(b, a, margin).map(|normal| -normal)
        }
        _ => speculative(a, b, margin).map(|manifold| manifold.normal),
    };
    near.map_or(Proximity::Apart, Proximity::Near)
}

/// Two circles that do not overlap: near while the gap between them is
/// under `margin`.
fn circle_circle(a: Shape<'_>, b: Shape<'_>, margin: f32) -> Option<Vec2> {
    let reach = a.0.world_radius(a.1) + b.0.world_radius(b.1) + margin;
    let delta = a.1.translation - b.1.translation;
    let distance_squared = delta.length_squared();
    // A NaN distance is apart, said outright: `>=` alone lets it through.
    if distance_squared.is_nan() || distance_squared >= reach * reach {
        return None;
    }
    let distance = distance_squared.sqrt();
    Some(if distance > EPSILON {
        delta / distance
    } else {
        FALLBACK_NORMAL
    })
}

/// A box and a circle that do not overlap, solved in the box's frame as
/// `box_circle` is: near while the circle's edge is under `margin` from the
/// box's nearest point.
fn box_circle(a: Shape<'_>, b: Shape<'_>, margin: f32) -> Option<Vec2> {
    let half = a.0.world_half_extents(a.1);
    let reach = b.0.world_radius(b.1) + margin;
    let centre = Vec2::from_angle(-a.1.rotation).rotate(b.1.translation - a.1.translation);
    let offset = centre - centre.clamp(-half, half);
    let distance_squared = offset.length_squared();
    // A centre in the box overlaps, which the caller has ruled out; checked
    // all the same, since normalising its zero offset would be NaN.
    // A NaN distance is apart, said outright: `>=` alone lets it through.
    if distance_squared.is_nan()
        || distance_squared >= reach * reach
        || distance_squared <= EPSILON * EPSILON
    {
        return None;
    }
    // `offset` points from the box towards the circle; away from `b` is its
    // negation.
    Some(Vec2::from_angle(a.1.rotation).rotate(-offset / distance_squared.sqrt()))
}

/// Two boxes apart by less than `margin` along every face axis, at least one
/// of those separations zero or more — `best_a` and `best_b` each box's best
/// face against the other, as `(edge, separation)`: near when their outlines
/// are under `margin` apart.
pub(super) fn near_boxes(
    corners_a: &[Vec2; 4],
    corners_b: &[Vec2; 4],
    best_a: (usize, f32),
    best_b: (usize, f32),
    margin: f32,
) -> Option<Vec2> {
    // The best face of all; a face normal of `a` points at `b`, so away
    // from `b` is its negation.
    // (On a corner facing a corner this face can differ from `speculative`'s
    // direction — 2 pairs in 171k, ~35° — which only a one-way arc reads.)
    let (reference, incident, edge, sign) = if best_b.1 > best_a.1 {
        (corners_b, corners_a, best_b.0, 1.0)
    } else {
        (corners_a, corners_b, best_a.0, -1.0)
    };
    let (start, along) = (reference[edge], reference[(edge + 1) % 4] - reference[edge]);
    let outward = Vec2::new(along.y, -along.x);
    let face = outward.normalize_or_zero() * sign;

    // The usual near pair, a face over a face or a corner: the incident
    // corner nearest the best face lies in front of it, so that corner is
    // the face's separation away and no point is nearer — the distance *is*
    // the separation, already under `margin`.
    let deepest = incident
        .iter()
        .min_by(|p, q| {
            outward
                .dot(**p - start)
                .total_cmp(&outward.dot(**q - start))
        })
        .expect("a box has four corners");
    let t = (*deepest - start).dot(along);
    if (0.0..=along.length_squared()).contains(&t) {
        return Some(face);
    }

    // Otherwise a corner faces a corner, which can be under `margin` along
    // every face axis while farther than that: the outlines' own distance
    // decides, a corner of either against an edge of the other.
    let (mut closest, mut away) = (f32::INFINITY, face);
    for (from, to, sign) in [(corners_a, corners_b, 1.0), (corners_b, corners_a, -1.0)] {
        for corner in from {
            for edge in 0..4 {
                let (start, end) = (to[edge], to[(edge + 1) % 4]);
                let along = end - start;
                let t = ((*corner - start).dot(along) / along.length_squared()).clamp(0.0, 1.0);
                let gap = *corner - (start + along * t);
                let distance = gap.length_squared();
                if distance < closest {
                    closest = distance;
                    away = gap * sign;
                }
            }
        }
    }
    if closest >= margin * margin {
        return None;
    }
    let distance = closest.sqrt();
    Some(if distance > EPSILON {
        away / distance
    } else {
        face
    })
}

#[cfg(test)]
mod tests;
