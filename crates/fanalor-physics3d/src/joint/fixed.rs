//! A fixed joint: the anchors held together and the turn kept (2D's weld),
//! and the held turn on its own, which a slider keeps too.

use super::angles::{error, relative};
use super::block::solve3;
use super::{point, JointConstraint, Side};
use crate::softness::Softness;

/// One solve: the turn, then the anchors — solved last, so they win.
pub(super) fn solve(
    joint: &mut JointConstraint,
    a: &mut Side,
    b: &mut Side,
    softness: Softness,
    use_bias: bool,
) {
    hold_turn(joint, a, b, softness, use_bias);
    point::solve(joint, a, b, softness, use_bias);
}

/// `a`'s turn against `b`'s kept at the reference: three rows at once,
/// the error the shorter way round, in the world.
pub(super) fn hold_turn(
    joint: &mut JointConstraint,
    a: &mut Side,
    b: &mut Side,
    softness: Softness,
    use_bias: bool,
) {
    let (q_a, q_b) = joint.rotations(a, b);
    let cdot = a.w - b.w;
    let (mut bias, mut mass_scale, mut impulse_scale) =
        (fanalor_render::glam::Vec3::ZERO, 1.0, 0.0);
    if use_bias {
        bias = q_b * error(relative(q_a, q_b, joint.reference)) * softness.bias_rate;
        mass_scale = softness.mass_scale;
        impulse_scale = softness.impulse_scale;
    }
    let Some(solved) = solve3(a.i + b.i, cdot + bias) else {
        // Neither side can turn.
        return;
    };
    let old = joint.impulses.angular;
    let total = old - mass_scale * solved - impulse_scale * old;
    joint.impulses.angular = total;
    a.turn(total - old);
    b.turn(old - total);
}
