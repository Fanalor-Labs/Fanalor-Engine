//! A hinge: the anchors held together and `a` turning only about the axis,
//! with a spring, a motor and a limit about it (2D's revolute, Jolt's
//! `HingeConstraint`).

use fanalor_render::glam::{Vec2, Vec3};
use fanalor_scene::JointKind3D;

use super::angles::{relative, twist};
use super::block::solve2;
use super::limit::{self, OneSided};
use super::{point, JointConstraint, Row, Side};
use crate::softness::Softness;

/// One solve, Box2D's revolute order: the spring, the motor, the limit,
/// then the axes held together and the anchors — solved last, so they win.
pub(super) fn solve(
    joint: &mut JointConstraint,
    a: &mut Side,
    b: &mut Side,
    softness: Softness,
    h: f32,
    use_bias: bool,
) {
    let JointKind3D::Hinge {
        limit,
        motor,
        spring,
        ..
    } = joint.kind
    else {
        return;
    };
    let (q_a, q_b) = joint.rotations(a, b);
    let n = q_b * joint.axis;
    let row = point::anchored(joint, a, b, Row::angular(n));
    let angle = twist(relative(q_a, q_b, joint.reference), joint.axis);
    // What the rows push the anchors with is the anchors' impulse too: the
    // joint's load, and what warm starts them.
    let mut anchors = Vec3::ZERO;
    if let Some(spring) = spring.filter(|s| s.hertz > 0.0) {
        let s = joint.spring;
        anchors += limit::spring(
            &row,
            a,
            b,
            &mut joint.impulses.spring,
            angle - spring.rest,
            s,
        );
    }
    if let Some(motor) = motor {
        anchors += limit::motor(
            &row,
            a,
            b,
            &mut joint.impulses.motor,
            motor.speed,
            h * motor.max_torque,
        );
    }
    if let Some(limit) = limit {
        let lower = OneSided {
            row,
            c: angle - limit.lower,
            softness,
            always: false,
        };
        anchors += lower.solve(a, b, &mut joint.impulses.lower, h, use_bias);
        let upper = OneSided {
            row: row.reversed(),
            c: limit.upper - angle,
            softness,
            always: false,
        };
        anchors += upper.solve(a, b, &mut joint.impulses.upper, h, use_bias);
    }
    joint.impulses.linear += anchors;
    hold_axis(joint, a, b, softness, use_bias);
    point::solve(joint, a, b, softness, use_bias);
}

/// `a`'s axis kept on `b`'s: the two turns across it, at once.
fn hold_axis(
    joint: &mut JointConstraint,
    a: &mut Side,
    b: &mut Side,
    softness: Softness,
    use_bias: bool,
) {
    let (q_a, q_b) = joint.rotations(a, b);
    let (n_a, n_b) = (joint.axis_of_a(q_a), q_b * joint.axis);
    let (t1, t2) = n_b.any_orthonormal_pair();
    let spin = a.w - b.w;
    let cdot = Vec2::new(t1.dot(spin), t2.dot(spin));
    let (mut bias, mut mass_scale, mut impulse_scale) = (Vec2::ZERO, 1.0, 0.0);
    if use_bias {
        // Turning `a` by θ about t₁ moves its axis to n_b + θ t₁ × n_b,
        // and n_b × n_a = θ t₁.
        let c = n_b.cross(n_a);
        bias = Vec2::new(t1.dot(c), t2.dot(c)) * softness.bias_rate;
        mass_scale = softness.mass_scale;
        impulse_scale = softness.impulse_scale;
    }
    let k = a.i + b.i;
    let (k11, k12, k22) = (t1.dot(k * t1), t1.dot(k * t2), t2.dot(k * t2));
    let Some(solved) = solve2(k11, k12, k22, cdot + bias) else {
        return;
    };
    let held = joint.impulses.angular;
    let old = Vec2::new(t1.dot(held), t2.dot(held));
    let total = old - mass_scale * solved - impulse_scale * old;
    joint.impulses.angular = t1 * total.x + t2 * total.y;
    let applied = t1 * (total.x - old.x) + t2 * (total.y - old.y);
    a.turn(applied);
    b.turn(-applied);
}

/// The hinge's impulses from before, at the start of a sub-step: the held
/// axes' across the axis as it stands now, and the spring's, the motor's
/// and the limits' about it — alone, their push at the anchors being in
/// the anchors' impulse, warm started before.
pub(super) fn warm_start(joint: &JointConstraint, a: &mut Side, b: &mut Side) {
    let (_, q_b) = joint.rotations(a, b);
    let n = q_b * joint.axis;
    let i = &joint.impulses;
    let held = i.angular - n * n.dot(i.angular);
    a.turn(held);
    b.turn(-held);
    Row::angular(n).push(a, b, i.spring + i.motor + i.lower - i.upper);
}
