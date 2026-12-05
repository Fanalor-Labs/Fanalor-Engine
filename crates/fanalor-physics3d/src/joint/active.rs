//! The impulses a joint starts a step from: only those of the parts it has.
//!
//! 2D's rule (`solver/joint/active.rs`): every impulse is warm started and
//! stored back each step, so a part nothing solves any more — a motor
//! switched off, a limit removed, a kind changed — would push with its last
//! impulse for ever. The step keeps only the impulses of the parts the kind
//! has and uses now, a motor's and a mouse's within what they may now push
//! with, and every one a number.

use fanalor_render::glam::Vec3;
use fanalor_scene::{JointImpulses3D, JointKind3D, RestSpring};

/// `impulses` with every part of `kind` that is absent or does nothing
/// zeroed, and every capped part within its cap over a sub-step `h` long.
pub(super) fn active(kind: &JointKind3D, impulses: &JointImpulses3D, h: f32) -> JointImpulses3D {
    let i = impulses;
    let mut kept = JointImpulses3D::default();
    let springs = |spring: Option<RestSpring>| spring.is_some_and(|s| s.hertz > 0.0);
    // A cap that is not a number holds nothing.
    let cap = |most: f32| (h * most.max(0.0)).max(0.0);
    let within = |impulse: f32, most: f32| impulse.clamp(-cap(most), cap(most));
    match *kind {
        JointKind3D::Fixed => {
            kept.linear = i.linear;
            kept.angular = i.angular;
        }
        JointKind3D::Hinge {
            limit,
            motor,
            spring,
            ..
        } => {
            kept.linear = i.linear;
            kept.angular = i.angular;
            if springs(spring) {
                kept.spring = i.spring;
            }
            if let Some(motor) = motor {
                kept.motor = within(i.motor, motor.max_torque);
            }
            if limit.is_some() {
                (kept.lower, kept.upper) = (i.lower, i.upper);
            }
        }
        JointKind3D::Ball {
            cone_limit,
            twist_limit,
            ..
        } => {
            kept.linear = i.linear;
            if cone_limit.is_some() {
                kept.cone = i.cone;
            }
            if twist_limit.is_some() {
                (kept.lower, kept.upper) = (i.lower, i.upper);
            }
        }
        JointKind3D::Prismatic {
            limit,
            motor,
            spring,
            ..
        } => {
            kept.linear = i.linear;
            kept.angular = i.angular;
            if springs(spring) {
                kept.spring = i.spring;
            }
            if let Some(motor) = motor {
                kept.motor = within(i.motor, motor.max_force);
            }
            if limit.is_some() {
                (kept.lower, kept.upper) = (i.lower, i.upper);
            }
        }
        JointKind3D::Distance { min, max, .. } => {
            if min < max {
                if min > 0.0 {
                    kept.lower = i.lower;
                }
                kept.upper = i.upper;
            } else {
                kept.axial = i.axial;
            }
        }
        JointKind3D::Mouse { max_force, .. } => {
            kept.linear = i.linear.clamp_length_max(cap(max_force));
        }
    }
    // Whatever is kept is a number: one that is not would spread to the
    // bodies on the next warm start.
    let finite = |v: f32| if v.is_finite() { v } else { 0.0 };
    let vector = |v: Vec3| if v.is_finite() { v } else { Vec3::ZERO };
    JointImpulses3D {
        linear: vector(kept.linear),
        angular: vector(kept.angular),
        axial: finite(kept.axial),
        spring: finite(kept.spring),
        motor: finite(kept.motor),
        lower: finite(kept.lower),
        upper: finite(kept.upper),
        cone: finite(kept.cone),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fanalor_scene::Motor;

    fn every(value: f32) -> JointImpulses3D {
        JointImpulses3D {
            linear: Vec3::splat(value),
            angular: Vec3::splat(value),
            axial: value,
            spring: value,
            motor: value,
            lower: value,
            upper: value,
            cone: value,
        }
    }

    #[test]
    fn a_hinge_keeps_only_the_parts_it_has_and_its_motor_within_its_torque() {
        let bare = active(&JointKind3D::hinge(Vec3::Y), &every(1.0), 0.01);
        assert_eq!(
            bare,
            JointImpulses3D {
                linear: Vec3::ONE,
                angular: Vec3::ONE,
                ..JointImpulses3D::default()
            }
        );
        let driven = JointKind3D::Hinge {
            axis: Vec3::Y,
            limit: None,
            motor: Some(Motor {
                speed: 1.0,
                max_torque: 50.0,
            }),
            spring: None,
        };
        assert_eq!(active(&driven, &every(1.0), 0.01).motor, 0.5);
    }

    #[test]
    fn a_rope_a_mouse_past_its_force_and_a_broken_number_are_reset() {
        let rope = active(&JointKind3D::rope(2.0), &every(1.0), 0.01);
        assert_eq!((rope.lower, rope.upper, rope.axial), (0.0, 1.0, 0.0));
        let mouse = JointKind3D::Mouse {
            max_force: 10.0,
            hertz: 5.0,
            damping_ratio: 0.7,
        };
        let kept = active(&mouse, &every(1.0), 0.01);
        assert!((kept.linear.length() - 0.1).abs() < 1e-6, "{}", kept.linear);
        let broken = active(&JointKind3D::Fixed, &every(f32::NAN), 0.01);
        assert_eq!(broken, JointImpulses3D::default());
    }
}
