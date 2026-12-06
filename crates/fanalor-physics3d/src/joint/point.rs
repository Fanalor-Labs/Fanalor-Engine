//! The two anchors held together — the part a fixed joint, a hinge and a
//! ball share (Box2D's point constraint, three rows at once) — and, soft
//! and capped, a mouse joint's pull.

use fanalor_render::glam::{Mat3, Vec3};

use super::block::{skew, solve3};
use super::row::Along;
use super::{JointConstraint, Row, Side};
use crate::softness::Softness;

/// One solve of the anchors' constraint, `softness` the joints' spring.
pub(super) fn solve(
    joint: &mut JointConstraint,
    a: &mut Side,
    b: &mut Side,
    softness: Softness,
    use_bias: bool,
) {
    hold(joint, a, b, use_bias.then_some(softness), f32::INFINITY);
}

/// The anchors pulled together by `soft` — or, with `None`, only their
/// relative speed taken out, the relax pass's rigid solve — with the
/// accumulated impulse no longer than `max_impulse`.
pub(super) fn hold(
    joint: &mut JointConstraint,
    a: &mut Side,
    b: &mut Side,
    soft: Option<Softness>,
    max_impulse: f32,
) {
    let (ra, rb) = joint.arms(a, b);
    let cdot = b.velocity_at(rb) - a.velocity_at(ra);
    let (mut bias, mut mass_scale, mut impulse_scale) = (Vec3::ZERO, 1.0, 0.0);
    if let Some(soft) = soft {
        bias = joint.separation(a, b, ra, rb) * soft.bias_rate;
        mass_scale = soft.mass_scale;
        impulse_scale = soft.impulse_scale;
    }
    let k = mass_matrix(a, b, ra, rb);
    let Some(solved) = solve3(k, cdot + bias) else {
        // Neither side can move: nothing to solve.
        return;
    };
    let old = joint.impulses.linear;
    let mut total = old - mass_scale * solved - impulse_scale * old;
    // `max_impulse` infinite never caps: no length is past it.
    if total.length() > max_impulse {
        total = total.normalize_or_zero() * max_impulse;
    }
    joint.impulses.linear = total;
    push(a, b, ra, rb, total - old);
}

/// The anchors' 3×3 effective mass, at the arms `ra` and `rb`: how an
/// impulse at them moves one against the other.
pub(super) fn mass_matrix(a: &Side, b: &Side, ra: Vec3, rb: Vec3) -> Mat3 {
    let (sa, sb) = (skew(ra), skew(rb));
    Mat3::from_diagonal(a.m + b.m) - sa * a.i * sa - sb * b.i * sb
}

/// `row` as a limit, motor or spring of a joint that holds its anchors
/// solves it: the anchors held while it acts ([`Along::anchored`]).
pub(super) fn anchored(joint: &JointConstraint, a: &Side, b: &Side, row: Row) -> Along {
    let (ra, rb) = joint.arms(a, b);
    Along::anchored(row, a, b, (ra, rb), mass_matrix(a, b, ra, rb))
}

/// `p` given to `b` at `rb` and taken from `a` at `ra`.
pub(super) fn push(a: &mut Side, b: &mut Side, ra: Vec3, rb: Vec3, p: Vec3) {
    a.take(ra, -p);
    b.take(rb, p);
}
