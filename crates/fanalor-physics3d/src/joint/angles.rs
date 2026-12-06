//! How far `a` has turned against `b`: the angles a hinge, a ball's twist
//! and cone, and a held turn read from the bodies' rotations.
//!
//! `r = q_b⁻¹ · q_a · R⁻¹` is `a`'s rotation in `b`'s frame less the
//! joint's reference `R`: the identity when the joint stands at zero. A
//! twist is `r`'s turn about an axis (the swing–twist split Jolt's
//! `SwingTwistConstraint` makes); a swing is how far `a`'s axis has left
//! `b`'s.

use std::f32::consts::{PI, TAU};

use fanalor_render::glam::{Quat, Vec3};

/// `a`'s rotation against `b`'s less `reference`, in `b`'s frame.
pub(super) fn relative(q_a: Quat, q_b: Quat, reference: Quat) -> Quat {
    (q_b.inverse() * q_a * reference.inverse()).normalize()
}

/// `r`'s turn about the unit `axis` (in `r`'s frame), in radians within
/// `(−π, π]`: counter-clockwise seen from the axis's tip.
pub(super) fn twist(r: Quat, axis: Vec3) -> f32 {
    let along = Vec3::new(r.x, r.y, r.z).dot(axis);
    wrap(2.0 * along.atan2(r.w))
}

/// `r` as a small turn: the axis times the angle, the shorter way round —
/// what a held turn pushes back against.
pub(super) fn error(r: Quat) -> Vec3 {
    let r = if r.w < 0.0 { -r } else { r };
    let (axis, angle) = r.to_axis_angle();
    if angle.is_finite() && axis.is_finite() {
        axis * angle
    } else {
        Vec3::ZERO
    }
}

/// `angle` brought within `(−π, π]`.
fn wrap(angle: f32) -> f32 {
    let wrapped = (angle + PI).rem_euclid(TAU) - PI;
    if wrapped <= -PI {
        wrapped + TAU
    } else {
        wrapped
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_twist_reads_the_turn_about_its_axis_whatever_the_swing() {
        let turned = Quat::from_rotation_y(0.7);
        assert!((twist(turned, Vec3::Y) - 0.7).abs() < 1e-5);
        assert!((twist(turned.inverse(), Vec3::Y) + 0.7).abs() < 1e-5);
        // A swing about another axis adds no twist.
        let swung = Quat::from_rotation_x(0.4) * turned;
        assert!((twist(swung, Vec3::Y) - 0.7).abs() < 0.05);
        assert!((twist(Quat::from_rotation_y(3.0), Vec3::Y) - 3.0).abs() < 1e-4);
        let past = twist(Quat::from_rotation_y(3.5), Vec3::Y);
        assert!((past - (3.5 - TAU)).abs() < 1e-4, "{past}");
    }

    #[test]
    fn an_error_is_the_shorter_turn_back() {
        let e = error(Quat::from_rotation_z(0.3));
        assert!((e - Vec3::Z * 0.3).length() < 1e-5, "{e}");
        let e = error(-Quat::from_rotation_z(0.3));
        assert!((e - Vec3::Z * 0.3).length() < 1e-5, "{e}");
        assert_eq!(error(Quat::IDENTITY), Vec3::ZERO);
        let r = relative(
            Quat::from_rotation_x(0.5),
            Quat::IDENTITY,
            Quat::from_rotation_x(0.5),
        );
        assert!(error(r).length() < 1e-5);
    }
}
