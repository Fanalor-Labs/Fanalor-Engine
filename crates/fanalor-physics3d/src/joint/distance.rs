//! A distance joint: the anchors kept between `min` and `max` apart — a
//! rod, a rope — the limits rigid or, with a spring, a bungee (Jolt's
//! `DistanceConstraint`; 2D's distance joint and Box2D's).

use fanalor_scene::JointKind3D;

use super::limit::OneSided;
use super::row::Along;
use super::{JointConstraint, Row, Side};
use crate::softness::Softness;

/// The row along the anchors — its speed how fast they part — and how far
/// apart they are; `None` with the anchors on one point, which gives no
/// direction to hold them along.
fn row(joint: &JointConstraint, a: &Side, b: &Side) -> Option<(Row, f32)> {
    let (ra, rb) = joint.arms(a, b);
    let d = joint.separation(a, b, ra, rb);
    let along = d.try_normalize()?;
    Some((Row::linear(-along, ra, rb), d.length()))
}

/// One solve. With `min` below `max`, the two limits; otherwise a rod
/// held at `max` — by the spring if there is one, rigidly if not.
pub(super) fn solve(
    joint: &mut JointConstraint,
    a: &mut Side,
    b: &mut Side,
    softness: Softness,
    h: f32,
    use_bias: bool,
) {
    let JointKind3D::Distance { min, max, spring } = joint.kind else {
        return;
    };
    let Some((row, now)) = row(joint, a, b) else {
        return;
    };
    let max = max.max(0.0);
    let sprung = spring.is_some_and(|s| s.hertz > 0.0);
    if min < max {
        let (soft, always) = if sprung {
            (joint.spring, true)
        } else {
            (softness, false)
        };
        if min > 0.0 {
            OneSided {
                row: Along::plain(row, a, b),
                c: now - min,
                softness: soft,
                always,
            }
            .solve(a, b, &mut joint.impulses.lower, h, use_bias);
        }
        OneSided {
            row: Along::plain(row.reversed(), a, b),
            c: max - now,
            softness: soft,
            always,
        }
        .solve(a, b, &mut joint.impulses.upper, h, use_bias);
    } else {
        let mass = row.mass(a, b);
        if mass == 0.0 {
            return;
        }
        let held = if sprung {
            joint.spring
        } else if use_bias {
            softness
        } else {
            Softness::RIGID
        };
        let bias = held.bias_rate * (now - max);
        let impulse = -held.mass_scale * mass * (row.speed(a, b) + bias)
            - held.impulse_scale * joint.impulses.axial;
        joint.impulses.axial += impulse;
        row.push(a, b, impulse);
    }
}

/// The rod's or the limits' impulses from before, along the anchors as
/// they stand now.
pub(super) fn warm_start(joint: &JointConstraint, a: &mut Side, b: &mut Side) {
    if let Some((row, _)) = row(joint, a, b) {
        let i = &joint.impulses;
        row.push(a, b, i.axial + i.lower - i.upper);
    }
}
