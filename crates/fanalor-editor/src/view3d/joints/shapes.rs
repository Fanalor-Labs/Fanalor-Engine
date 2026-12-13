//! The pieces a joint's gizmo is drawn from: an anchor's mark, an arc
//! about an axis, a line across one.

use fanalor_render::glam::{Quat, Vec3};

use super::super::overlays::Segment3D;

/// How many straight pieces stand in for a whole turn of an arc.
pub const ARC_SEGMENTS: usize = 48;

/// Three short lines through `at` along the world's axes, `half` each
/// way: a point's mark, seen from any side.
pub fn cross(out: &mut Vec<Segment3D>, at: Vec3, half: f32, color: [u8; 4]) {
    for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
        out.push((at - axis * half, at + axis * half, color));
    }
}

/// The arc of `radius` round `centre`, about `axis` (unit), from `from`
/// radians to `to` measured from `zero` (unit, across the axis) — in as
/// many pieces as its share of a turn needs, at least one. Nothing for an
/// arc of no number.
// An arc is its centre, axis, zero direction, radius and two angles: every
// argument is part of the shape.
#[allow(clippy::too_many_arguments)]
pub fn arc(
    out: &mut Vec<Segment3D>,
    centre: Vec3,
    axis: Vec3,
    zero: Vec3,
    radius: f32,
    from: f32,
    to: f32,
    color: [u8; 4],
) {
    if !(from.is_finite() && to.is_finite() && radius.is_finite()) {
        return;
    }
    let span = (to - from).clamp(-std::f32::consts::TAU, std::f32::consts::TAU);
    let pieces =
        ((span.abs() / std::f32::consts::TAU * ARC_SEGMENTS as f32).ceil() as usize).max(1);
    let point = |piece: usize| {
        let angle = from + span * piece as f32 / pieces as f32;
        centre + Quat::from_axis_angle(axis, angle) * zero * radius
    };
    for piece in 0..pieces {
        out.push((point(piece), point(piece + 1), color));
    }
}

/// A unit line across `axis` (unit): the same one for the same axis, so
/// a hinge's zero does not wander between frames.
pub fn perpendicular(axis: Vec3) -> Vec3 {
    axis.any_orthonormal_vector()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_arc_stays_on_its_circle_and_spans_its_angles() {
        let mut out = Vec::new();
        arc(
            &mut out,
            Vec3::ONE,
            Vec3::Y,
            Vec3::X,
            2.0,
            0.0,
            std::f32::consts::FRAC_PI_2,
            [0; 4],
        );
        assert_eq!(out.len(), ARC_SEGMENTS / 4);
        for (a, b, _) in &out {
            assert!((a.distance(Vec3::ONE) - 2.0).abs() < 1e-5);
            assert!((b.distance(Vec3::ONE) - 2.0).abs() < 1e-5);
        }
        let (start, end) = (out[0].0, out[out.len() - 1].1);
        assert!(start.distance(Vec3::new(3.0, 1.0, 1.0)) < 1e-5, "{start}");
        // A quarter turn about +Y carries +X to −Z.
        assert!(end.distance(Vec3::new(1.0, 1.0, -1.0)) < 1e-5, "{end}");
    }

    #[test]
    fn an_arc_of_no_number_draws_nothing_and_a_point_one_piece() {
        let mut out = Vec::new();
        arc(
            &mut out,
            Vec3::ZERO,
            Vec3::Y,
            Vec3::X,
            1.0,
            f32::NAN,
            1.0,
            [0; 4],
        );
        assert!(out.is_empty());
        arc(
            &mut out,
            Vec3::ZERO,
            Vec3::Y,
            Vec3::X,
            1.0,
            0.5,
            0.5,
            [0; 4],
        );
        assert_eq!(out.len(), 1);
    }

    #[test]
    fn a_perpendicular_is_across_its_axis() {
        for axis in [Vec3::X, Vec3::NEG_Y, Vec3::new(1.0, 2.0, 3.0).normalize()] {
            let across = perpendicular(axis);
            assert!(across.dot(axis).abs() < 1e-6 && (across.length() - 1.0).abs() < 1e-6);
        }
    }
}
