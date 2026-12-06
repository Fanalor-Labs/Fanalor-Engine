//! Whether a joint's kind holds only numbers the solver can use.
//!
//! A spring's rest, a limit or a distance that is not finite reaches the
//! bodies as a NaN within a few steps (a hinge's spring at rest NaN left
//! its body NaN in half a second), so such a kind joins nothing, as a zero
//! axis does. A motor's speed and a cap — a motor's torque or force, a
//! mouse's force — are guarded where they are used, and an infinite cap is
//! a cap that never binds, so they are left to those guards.

use fanalor_scene::{AngleLimit, JointKind3D, RestSpring, Spring, TranslationLimit};

/// Whether every rest, limit, distance and spring rate in `kind` is a
/// finite number.
pub(super) fn finite(kind: &JointKind3D) -> bool {
    let all = |numbers: &[f32]| numbers.iter().all(|n| n.is_finite());
    let rest = |s: Option<RestSpring>| s.is_none_or(|s| all(&[s.rest, s.hertz, s.damping_ratio]));
    let spring = |s: Option<Spring>| s.is_none_or(|s| all(&[s.hertz, s.damping_ratio]));
    let angles = |l: Option<AngleLimit>| l.is_none_or(|l| all(&[l.lower, l.upper]));
    let travel = |l: Option<TranslationLimit>| l.is_none_or(|l| all(&[l.lower, l.upper]));
    match *kind {
        JointKind3D::Fixed => true,
        JointKind3D::Hinge {
            limit, spring: s, ..
        } => angles(limit) && rest(s),
        JointKind3D::Ball {
            cone_limit,
            twist_limit,
            ..
        } => cone_limit.is_none_or(f32::is_finite) && angles(twist_limit),
        JointKind3D::Prismatic {
            limit, spring: s, ..
        } => travel(limit) && rest(s),
        JointKind3D::Distance {
            min,
            max,
            spring: s,
        } => all(&[min, max]) && spring(s),
        JointKind3D::Mouse {
            hertz,
            damping_ratio,
            ..
        } => all(&[hertz, damping_ratio]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fanalor_render::glam::Vec3;

    #[test]
    fn a_rest_a_limit_or_a_distance_that_is_not_a_number_is_refused() {
        assert!(finite(&JointKind3D::hinge(Vec3::Z)));
        assert!(finite(&JointKind3D::rope(2.0)));
        let rest = JointKind3D::Hinge {
            axis: Vec3::Z,
            limit: None,
            motor: None,
            spring: Some(RestSpring {
                rest: f32::NAN,
                ..RestSpring::default()
            }),
        };
        assert!(!finite(&rest));
        assert!(!finite(&JointKind3D::rope(f32::INFINITY)));
    }
}
