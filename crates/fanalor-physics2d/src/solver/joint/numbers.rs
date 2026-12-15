//! Whether a joint's kind holds only numbers the solver can use.
//!
//! A spring's rest, a reference angle, a limit, a length or a spring rate
//! that is not finite reaches the bodies as a NaN within a few steps (a
//! revolute's spring at rest NaN left its body NaN), so such a kind joins
//! nothing, as a zero axis does. A motor's speed and a cap — a motor's
//! torque or force, a mouse's force — are guarded where they are used, and
//! an infinite cap is a cap that never binds, so they are left to those
//! guards.

use fanalor_scene::{AngleLimit, JointKind2D, RestSpring, Spring, TranslationLimit};

/// Whether every rest, reference angle, limit, length and spring rate in
/// `kind` is a finite number.
pub(super) fn finite(kind: &JointKind2D) -> bool {
    let all = |numbers: &[f32]| numbers.iter().all(|n| n.is_finite());
    let rest = |s: Option<RestSpring>| s.is_none_or(|s| all(&[s.rest, s.hertz, s.damping_ratio]));
    let spring = |s: Option<Spring>| s.is_none_or(|s| all(&[s.hertz, s.damping_ratio]));
    let angles = |l: Option<AngleLimit>| l.is_none_or(|l| all(&[l.lower, l.upper]));
    let travel = |l: Option<TranslationLimit>| l.is_none_or(|l| all(&[l.lower, l.upper]));
    match *kind {
        JointKind2D::Revolute {
            reference_angle,
            limit,
            spring: s,
            ..
        } => reference_angle.is_finite() && angles(limit) && rest(s),
        JointKind2D::Distance {
            length,
            min,
            max,
            spring: s,
        } => all(&[length, min, max]) && spring(s),
        JointKind2D::Weld { reference_angle } => reference_angle.is_finite(),
        JointKind2D::Wheel {
            spring: s, limit, ..
        } => rest(s) && travel(limit),
        JointKind2D::Prismatic {
            reference_angle,
            limit,
            spring: s,
            ..
        } => reference_angle.is_finite() && travel(limit) && rest(s),
        JointKind2D::Mouse {
            hertz,
            damping_ratio,
            ..
        } => all(&[hertz, damping_ratio]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rest_a_reference_or_a_length_that_is_not_a_number_is_refused() {
        assert!(finite(&JointKind2D::default()));
        assert!(finite(&JointKind2D::rope(2.0)));
        assert!(!finite(&JointKind2D::Weld {
            reference_angle: f32::NAN
        }));
        assert!(!finite(&JointKind2D::rod(f32::INFINITY)));
    }
}
