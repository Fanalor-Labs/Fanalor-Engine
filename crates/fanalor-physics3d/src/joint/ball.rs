//! A ball joint: the anchors held together and `a` free to turn every way,
//! within an optional cone about the axis and an optional twist about it
//! (Jolt's `SwingTwistConstraint`, Godot's `ConeTwistJoint3D`).

use fanalor_render::glam::Vec3;
use fanalor_scene::JointKind3D;

use super::angles::{relative, twist};
use super::limit::OneSided;
use super::row::Along;
use super::{point, JointConstraint, Row, Side};
use crate::softness::Softness;

/// The cone's row and how far inside it `a`'s axis is, or `None` when the
/// axes coincide and no swing has a direction.
fn cone(joint: &JointConstraint, a: &Side, b: &Side, limit: f32) -> Option<(Along, f32)> {
    let (q_a, q_b) = joint.rotations(a, b);
    let (n_a, n_b) = (joint.axis_of_a(q_a), q_b * joint.axis);
    let cross = n_b.cross(n_a);
    let (sin, cos) = (cross.length(), n_b.dot(n_a));
    let swing = sin.atan2(cos);
    let about = if sin > 1.0e-6 {
        cross / sin
    } else if cos < 0.0 {
        // Turned right round: any axis across it swings it back.
        n_b.any_orthonormal_vector()
    } else {
        return None;
    };
    // The swing grows at `(ω_a − ω_b) · about`; the room left shrinks.
    let row = point::anchored(joint, a, b, Row::angular(about));
    Some((row.reversed(), limit - swing))
}

/// The twist's row and angle: about the two axes' mean, read about `b`'s.
fn twisting(joint: &JointConstraint, a: &Side, b: &Side) -> (Along, f32) {
    let (q_a, q_b) = joint.rotations(a, b);
    let (n_a, n_b) = (joint.axis_of_a(q_a), q_b * joint.axis);
    let mean = (n_a + n_b).try_normalize().unwrap_or(n_b);
    let angle = twist(relative(q_a, q_b, joint.reference), joint.axis);
    (point::anchored(joint, a, b, Row::angular(mean)), angle)
}

/// One solve: the cone, the twist, then the anchors.
pub(super) fn solve(
    joint: &mut JointConstraint,
    a: &mut Side,
    b: &mut Side,
    softness: Softness,
    h: f32,
    use_bias: bool,
) {
    let JointKind3D::Ball {
        cone_limit,
        twist_limit,
        ..
    } = joint.kind
    else {
        return;
    };
    // What the limits push the anchors with is the anchors' impulse too:
    // the joint's load, and what warm starts them.
    let mut anchors = Vec3::ZERO;
    if let Some(limit) = cone_limit {
        match cone(joint, a, b, limit.max(0.0)) {
            Some((row, c)) => {
                anchors += OneSided {
                    row,
                    c,
                    softness,
                    always: false,
                }
                .solve(a, b, &mut joint.impulses.cone, h, use_bias);
            }
            // Square in the middle of the cone: nothing to push against.
            None => joint.impulses.cone = 0.0,
        }
    }
    if let Some(limit) = twist_limit {
        let (row, angle) = twisting(joint, a, b);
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
    point::solve(joint, a, b, softness, use_bias);
}

/// The limits' impulses from before, along their rows as they stand now —
/// alone, their push at the anchors being in the anchors' impulse, warm
/// started before.
pub(super) fn warm_start(joint: &JointConstraint, a: &mut Side, b: &mut Side) {
    let JointKind3D::Ball { cone_limit, .. } = joint.kind else {
        return;
    };
    let i = joint.impulses;
    if let Some((row, _)) = cone_limit.and_then(|limit| cone(joint, a, b, limit)) {
        row.push_alone(a, b, i.cone);
    }
    if i.lower != 0.0 || i.upper != 0.0 {
        let (row, _) = twisting(joint, a, b);
        row.push_alone(a, b, i.lower - i.upper);
    }
}
