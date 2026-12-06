//! A mouse joint: `a`'s anchor pulled towards a target by a spring no
//! stronger than its `max_force` — 2D's (`solver/joint/mouse.rs`), the
//! point constraint soft and capped. As there, the angular damping Box2D
//! adds is left out: a body picked off its centre swings about the grip.

use fanalor_scene::JointKind3D;

use super::{point, JointConstraint, Side};
use crate::softness::Softness;

/// One solve. The spring pulls in the relax pass too: the pull is the
/// joint's behaviour, not an error being corrected. With no frequency it
/// pulls as hard as a joint holds its anchors.
pub(super) fn solve(
    joint: &mut JointConstraint,
    a: &mut Side,
    b: &mut Side,
    softness: Softness,
    h: f32,
    use_bias: bool,
) {
    let JointKind3D::Mouse {
        max_force, hertz, ..
    } = joint.kind
    else {
        return;
    };
    let soft = if hertz > 0.0 {
        Some(joint.spring)
    } else {
        use_bias.then_some(softness)
    };
    // `max` of a NaN is the other side: a broken force pulls with none.
    point::hold(joint, a, b, soft, max_force.max(0.0) * h);
}
