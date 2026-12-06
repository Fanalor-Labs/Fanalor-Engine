//! One side of a limit, a motor and a spring along a row ([`Along`]): the parts a
//! hinge, a ball's twist and cone, a slider and a rope share.

use fanalor_render::glam::Vec3;

use super::row::Along;
use super::Side;
use crate::softness::Softness;

/// The bias and scales of one side of a limit `c` away from it: inside the
/// limit, speculative — exactly the speed that closes the gap in a sub-step
/// — and past it pushed back softly, or not at all in the relax pass. 2D's
/// `limit_terms`.
pub(super) fn terms(c: f32, softness: Softness, h: f32, use_bias: bool) -> (f32, f32, f32) {
    if c > 0.0 {
        (c / h, 1.0, 0.0)
    } else if use_bias {
        (
            c * softness.bias_rate,
            softness.mass_scale,
            softness.impulse_scale,
        )
    } else {
        (0.0, 1.0, 0.0)
    }
}

/// Keeps `c` — a distance from a limit whose rate is `row`'s speed — at or
/// above zero, the impulse it needed accumulated in `accumulated`, never
/// below zero: a limit pushes, it does not pull. Each solve answers the
/// push it gave the anchors with it ([`Along::push`]).
pub(super) struct OneSided {
    pub(super) row: Along,
    pub(super) c: f32,
    /// The limit's spring: the joints' own in a sub-step, a bungee's in
    /// both passes.
    pub(super) softness: Softness,
    /// Whether the softness pushes past the limit in the relax pass too —
    /// a spring is the joint's behaviour, not an error corrected.
    pub(super) always: bool,
}

impl OneSided {
    pub(super) fn solve(
        &self,
        a: &mut Side,
        b: &mut Side,
        accumulated: &mut f32,
        h: f32,
        use_bias: bool,
    ) -> Vec3 {
        let mass = self.row.mass();
        if mass == 0.0 {
            return Vec3::ZERO;
        }
        let (bias, mass_scale, impulse_scale) =
            terms(self.c, self.softness, h, use_bias || self.always);
        let impulse =
            -mass * mass_scale * (self.row.speed(a, b) + bias) - impulse_scale * *accumulated;
        let total = (*accumulated + impulse).max(0.0);
        let applied = total - *accumulated;
        *accumulated = total;
        self.row.push(a, b, applied)
    }
}

/// A motor along `row`: drives its speed to `speed` with an accumulated
/// impulse within `max_impulse` either way. Answers the anchors' push.
pub(super) fn motor(
    row: &Along,
    a: &mut Side,
    b: &mut Side,
    accumulated: &mut f32,
    speed: f32,
    max_impulse: f32,
) -> Vec3 {
    let mass = row.mass();
    if mass == 0.0 || !speed.is_finite() {
        return Vec3::ZERO;
    }
    let impulse = -mass * (row.speed(a, b) - speed);
    let max = max_impulse.max(0.0);
    let old = *accumulated;
    *accumulated = (old + impulse).clamp(-max, max);
    row.push(a, b, *accumulated - old)
}

/// A spring along `row` pulling `c` — the distance from its rest — to zero.
/// It acts in the relax pass too, as every joint spring does in 2D.
/// Answers the anchors' push.
pub(super) fn spring(
    row: &Along,
    a: &mut Side,
    b: &mut Side,
    accumulated: &mut f32,
    c: f32,
    s: Softness,
) -> Vec3 {
    let mass = row.mass();
    if mass == 0.0 {
        return Vec3::ZERO;
    }
    let impulse =
        -s.mass_scale * mass * (row.speed(a, b) + s.bias_rate * c) - s.impulse_scale * *accumulated;
    *accumulated += impulse;
    row.push(a, b, impulse)
}
