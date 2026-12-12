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
    if distance_squared >= reach * reach {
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
    if distance_squared >= reach * reach || distance_squared <= EPSILON * EPSILON {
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
mod tests {
    use super::*;
    use crate::narrow::tests::{at, boxed, circle};
    use fanalor_scene::{ConvexPolygon, Transform2D};

    const MARGIN: f32 = 0.02;

    fn near(a: Shape<'_>, b: Shape<'_>, margin: f32) -> Option<Vec2> {
        match proximity(a, b, margin) {
            Proximity::Overlap(manifold) => Some(manifold.normal),
            Proximity::Near(normal) => Some(normal),
            Proximity::Apart => None,
        }
    }

    /// `proximity` agrees with `manifold` on the overlaps, and with
    /// `speculative` on whether, and near enough on which way.
    fn agrees(a: Shape<'_>, b: Shape<'_>) {
        let answer = proximity(a, b, MARGIN);
        match (answer, manifold(a, b)) {
            (Proximity::Overlap(fast), Some(general)) => assert_eq!(fast, general),
            (Proximity::Overlap(_), None) | (_, Some(_)) => {
                panic!("{a:?} {b:?}: {answer:?} against the manifold")
            }
            _ => {}
        }
        let fast = near(a, b, MARGIN);
        let general = speculative(a, b, MARGIN).map(|manifold| manifold.normal);
        assert_eq!(
            fast.is_some(),
            general.is_some(),
            "{a:?} {b:?}: {fast:?} {general:?}"
        );
        if let (Some(fast), Some(general)) = (fast, general) {
            assert!(
                fast.dot(general) > 0.99,
                "{a:?} {b:?}: {fast:?} {general:?}"
            );
            assert!((fast.length() - 1.0).abs() < 1e-4, "{fast:?}");
        }
    }

    fn turned(x: f32, y: f32, rotation: f32) -> Transform2D {
        Transform2D {
            rotation,
            ..at(x, y)
        }
    }

    #[test]
    fn circles_a_hair_apart_are_near_and_a_margin_apart_are_not() {
        let (c, origin) = (circle(0.5), at(0.0, 0.0));
        assert_eq!(
            proximity((&c, &at(1.01, 0.0)), (&c, &origin), MARGIN),
            Proximity::Near(Vec2::X)
        );
        assert_eq!(
            proximity((&c, &at(1.03, 0.0)), (&c, &origin), MARGIN),
            Proximity::Apart
        );
        for x in [0.9, 1.0, 1.005, 1.019, 1.021, 1.05] {
            agrees((&c, &at(x, 0.3)), (&c, &origin));
        }
    }

    #[test]
    fn a_circle_near_a_turned_box_agrees_with_the_general_test() {
        let (b, c) = (boxed(0.5), circle(0.25));
        for rotation in [0.0, 0.3, std::f32::consts::FRAC_PI_4, 2.0] {
            let at_box = turned(0.0, 0.0, rotation);
            for (x, y) in [
                (0.76, 0.0),
                (0.0, 0.765),
                (0.78, 0.0),
                (0.7, 0.7),
                (0.62, 0.62),
                (0.3, 0.0),
            ] {
                agrees((&b, &at_box), (&c, &at(x, y)));
                agrees((&c, &at(x, y)), (&b, &at_box));
            }
        }
    }

    #[test]
    fn boxes_face_to_face_and_corner_to_corner_agree_with_the_general_test() {
        let b = boxed(0.5);
        let origin = at(0.0, 0.0);
        // Overlapping, face to face a hair and a margin apart.
        for y in [0.9, 1.0, 1.01, 1.019, 1.021, 1.1] {
            agrees((&b, &at(0.3, y)), (&b, &origin));
        }
        // Corner to corner: within the margin on both face axes, farther
        // than it diagonally — the case face axes alone get wrong.
        let diagonal = 1.0 + 0.015;
        assert_eq!(
            proximity((&b, &at(diagonal, diagonal)), (&b, &origin), MARGIN),
            Proximity::Apart
        );
        agrees((&b, &at(diagonal, diagonal)), (&b, &origin));
        agrees((&b, &at(1.005, 1.005)), (&b, &origin));
        // Turned against each other.
        for rotation in [0.2, std::f32::consts::FRAC_PI_4, 1.3] {
            for x in [1.1, 1.2, 1.21, 1.22, 1.25] {
                agrees((&b, &turned(x, 0.1, rotation)), (&b, &origin));
            }
        }
    }

    #[test]
    fn no_margin_finds_only_overlaps() {
        let b = boxed(0.5);
        let c = circle(0.5);
        for margin in [0.0, -1.0, f32::NAN] {
            assert_eq!(
                proximity((&b, &at(0.0, 1.01)), (&b, &at(0.0, 0.0)), margin),
                Proximity::Apart
            );
            assert_eq!(
                proximity((&c, &at(0.0, 1.01)), (&c, &at(0.0, 0.0)), margin),
                Proximity::Apart
            );
            assert!(matches!(
                proximity((&b, &at(0.0, 0.9)), (&b, &at(0.0, 0.0)), margin),
                Proximity::Overlap(_)
            ));
        }
    }

    #[test]
    fn a_shape_with_no_area_is_apart_from_everything() {
        let flat = Collider2D::Box {
            half_extents: Vec2::ZERO,
        };
        assert_eq!(
            proximity((&flat, &at(0.0, 0.0)), (&boxed(0.5), &at(0.0, 0.0)), MARGIN),
            Proximity::Apart
        );
    }

    #[test]
    fn other_shapes_take_the_general_test() {
        let triangle = Collider2D::Polygon {
            points: ConvexPolygon::new(&[
                Vec2::new(-0.5, -0.5),
                Vec2::new(0.5, -0.5),
                Vec2::new(0.0, 0.5),
            ])
            .expect("a triangle is convex"),
            radius: 0.0,
        };
        for y in [0.9, 1.01, 1.05] {
            agrees((&triangle, &at(0.0, y)), (&boxed(0.5), &at(0.0, 0.0)));
        }
    }
}
