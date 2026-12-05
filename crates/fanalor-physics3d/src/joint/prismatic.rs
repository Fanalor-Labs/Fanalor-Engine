//! A slider: `a`'s anchor kept on the line through `b`'s along the axis
//! and its turn held, free only to slide — with a spring, a motor and
//! limits along the line (2D's prismatic, Jolt's `SliderConstraint`).
//!
//! As in 2D (`solver/joint/line.rs`), the arm on the base reaches from its
//! centre to the *mover's* anchor: a push along or across the line acts
//! where the mover is on it, not where the base's anchor is.

use fanalor_render::glam::{Vec2, Vec3};
use fanalor_scene::JointKind3D;

use super::block::solve2;
use super::fixed::hold_turn;
use super::limit::{self, OneSided};
use super::row::Along;
use super::{JointConstraint, Row, Side};
use crate::softness::Softness;

/// The line as the bodies stand now.
struct Line {
    /// How far the mover's anchor is along the axis from the base's.
    translation: f32,
    /// How far it is off the line, along each of `sides`.
    off: Vec2,
    along: Along,
    across: (Row, Row),
    /// The two directions across the axis.
    sides: (Vec3, Vec3),
}

impl Line {
    fn now(joint: &JointConstraint, a: &Side, b: &Side) -> Self {
        let (ra, rb) = joint.arms(a, b);
        let (_, q_b) = joint.rotations(a, b);
        let axis = q_b * joint.axis;
        // The mover's anchor less the base's.
        let d = -joint.separation(a, b, ra, rb);
        let base = rb + d;
        let (t1, t2) = axis.any_orthonormal_pair();
        Self {
            translation: axis.dot(d),
            off: Vec2::new(t1.dot(d), t2.dot(d)),
            along: Along::plain(Row::linear(axis, ra, base), a, b),
            across: (Row::linear(t1, ra, base), Row::linear(t2, ra, base)),
            sides: (t1, t2),
        }
    }
}

/// One solve, Box2D's order: the spring, the motor, the limits, then the
/// turn and the line — solved last, so they win.
pub(super) fn solve(
    joint: &mut JointConstraint,
    a: &mut Side,
    b: &mut Side,
    softness: Softness,
    h: f32,
    use_bias: bool,
) {
    let JointKind3D::Prismatic {
        limit,
        motor,
        spring,
        ..
    } = joint.kind
    else {
        return;
    };
    let line = Line::now(joint, a, b);
    if let Some(spring) = spring.filter(|s| s.hertz > 0.0) {
        let s = joint.spring;
        let c = line.translation - spring.rest;
        limit::spring(&line.along, a, b, &mut joint.impulses.spring, c, s);
    }
    if let Some(motor) = motor {
        limit::motor(
            &line.along,
            a,
            b,
            &mut joint.impulses.motor,
            motor.speed,
            h * motor.max_force,
        );
    }
    if let Some(limit) = limit {
        let lower = OneSided {
            row: line.along,
            c: line.translation - limit.lower,
            softness,
            always: false,
        };
        lower.solve(a, b, &mut joint.impulses.lower, h, use_bias);
        let upper = OneSided {
            row: line.along.reversed(),
            c: limit.upper - line.translation,
            softness,
            always: false,
        };
        upper.solve(a, b, &mut joint.impulses.upper, h, use_bias);
    }
    hold_turn(joint, a, b, softness, use_bias);
    hold_line(joint, a, b, softness, use_bias);
}

/// The mover's anchor kept on the line: the two rows across it, at once.
fn hold_line(
    joint: &mut JointConstraint,
    a: &mut Side,
    b: &mut Side,
    softness: Softness,
    use_bias: bool,
) {
    let line = Line::now(joint, a, b);
    let (r1, r2) = line.across;
    let (t1, t2) = line.sides;
    let cdot = Vec2::new(r1.speed(a, b), r2.speed(a, b));
    let (mut bias, mut mass_scale, mut impulse_scale) = (Vec2::ZERO, 1.0, 0.0);
    if use_bias {
        bias = line.off * softness.bias_rate;
        mass_scale = softness.mass_scale;
        impulse_scale = softness.impulse_scale;
    }
    let (k11, k12, k22) = (
        r1.coupling(&r1, a, b),
        r1.coupling(&r2, a, b),
        r2.coupling(&r2, a, b),
    );
    let Some(solved) = solve2(k11, k12, k22, cdot + bias) else {
        return;
    };
    let held = joint.impulses.linear;
    let old = Vec2::new(t1.dot(held), t2.dot(held));
    let total = old - mass_scale * solved - impulse_scale * old;
    joint.impulses.linear = t1 * total.x + t2 * total.y;
    r1.push(a, b, total.x - old.x);
    r2.push(a, b, total.y - old.y);
}

/// The slider's impulses from before, at the start of a sub-step: along
/// the line, across it as it stands now, and the held turn.
pub(super) fn warm_start(joint: &JointConstraint, a: &mut Side, b: &mut Side) {
    let line = Line::now(joint, a, b);
    let i = &joint.impulses;
    line.along
        .push(a, b, i.spring + i.motor + i.lower - i.upper);
    let (t1, t2) = line.sides;
    line.across.0.push(a, b, t1.dot(i.linear));
    line.across.1.push(a, b, t2.dot(i.linear));
    a.turn(i.angular);
    b.turn(-i.angular);
}
