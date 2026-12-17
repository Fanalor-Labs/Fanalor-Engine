//! The bodies Create ragdoll makes are kept from overlapping where they
//! stand unless they are linked (one's link holds it to the other): the
//! parts of one ragdoll collide with each other, and two thighs a quarter
//! of their length across, 18 cm apart, would push each other out the
//! frame the ragdoll falls — as a hand hanging by a chest's side would.
//! Unreal's physics asset turns such pairs' collision off; here the shapes
//! are made to fit instead, so nothing more is stored.
//!
//! The fit has floors, so it is not a guarantee: no radius is made under
//! 2 cm and no box side under 4 cm, so bones closer than that still
//! overlap; a box is tested at nine points along each round body's core;
//! and a capsule's core is taken as its whole bone, caps included — which
//! thins it a little more than it needs.

use fanalor_render::glam::Vec3;

use super::linked;
use super::size::{Body, MIN_RADIUS};

/// How many points along a capsule are tested against a box.
const SAMPLES: usize = 8;

/// The core of a round body: the line its radius is measured from — a
/// capsule's bone, a sphere's centre.
fn core(body: &Body) -> Option<(Vec3, Vec3, f32)> {
    match *body {
        Body::Capsule { from, to, radius } => Some((from, to, radius)),
        Body::Sphere { centre, radius } => Some((centre, centre, radius)),
        Body::Box { .. } => None,
    }
}

fn set_radius(body: &mut Body, to: f32) {
    if let Body::Capsule { radius, .. } | Body::Sphere { radius, .. } = body {
        *radius = to;
    }
}

/// Every two round bodies not linked are thinned until they meet at most:
/// each to half the distance between their cores, if it was more — and
/// never below 2 cm.
pub(super) fn rounds(above: &[Option<usize>], bodies: &mut [Option<Body>]) {
    for a in 0..bodies.len() {
        for b in a + 1..bodies.len() {
            if linked(above, a, b) {
                continue;
            }
            let (Some(ca), Some(cb)) = (
                bodies[a].as_ref().and_then(core),
                bodies[b].as_ref().and_then(core),
            ) else {
                continue;
            };
            let apart = segment_distance(ca.0, ca.1, cb.0, cb.1);
            if ca.2 + cb.2 <= apart {
                continue;
            }
            let most = (apart / 2.0).max(MIN_RADIUS);
            for (i, radius) in [(a, ca.2), (b, cb.2)] {
                if let Some(body) = bodies[i].as_mut() {
                    set_radius(body, radius.min(most));
                }
            }
        }
    }
}

/// Every box is cut back, on the side a round body not linked to it comes
/// in from, to that body's surface: a chest no wider than where the hands
/// hang.
pub(super) fn boxes(above: &[Option<usize>], bodies: &mut [Option<Body>]) {
    for b in 0..bodies.len() {
        for r in 0..bodies.len() {
            if r == b || linked(above, b, r) {
                continue;
            }
            let Some((from, to, radius)) = bodies[r].as_ref().and_then(core) else {
                continue;
            };
            if let Some(Body::Box { centre, turn, half }) = bodies[b].as_mut() {
                for step in 0..=SAMPLES {
                    let point = from.lerp(to, step as f32 / SAMPLES as f32);
                    cut(centre, *turn, half, point, radius);
                }
            }
        }
    }
}

/// Cuts the box at `centre` back from a ball of `radius` at `point`, if
/// they overlap: on the side the ball is nearest to being out of.
fn cut(
    centre: &mut Vec3,
    turn: fanalor_render::glam::Quat,
    half: &mut Vec3,
    point: Vec3,
    radius: f32,
) {
    let local = turn.inverse() * (point - *centre);
    let inside = (0..3).all(|k| local[k].abs() < half[k] + radius);
    if !inside {
        return;
    }
    let side = (0..3)
        .max_by(|&i, &j| (local[i].abs() - half[i]).total_cmp(&(local[j].abs() - half[j])))
        .expect("three axes");
    let (mut low, mut high) = (-half[side], half[side]);
    if local[side] >= 0.0 {
        high = (local[side] - radius).max(low + 2.0 * MIN_RADIUS);
    } else {
        low = (local[side] + radius).min(high - 2.0 * MIN_RADIUS);
    }
    let mut shift = Vec3::ZERO;
    shift[side] = (low + high) / 2.0;
    half[side] = (high - low) / 2.0;
    *centre += turn * shift;
}

/// The least distance between the segments `p0`–`p1` and `q0`–`q1`
/// (either may be a point): Ericson's closest points of two segments.
pub(super) fn segment_distance(p0: Vec3, p1: Vec3, q0: Vec3, q1: Vec3) -> f32 {
    let d1 = p1 - p0;
    let d2 = q1 - q0;
    let r = p0 - q0;
    let a = d1.length_squared();
    let e = d2.length_squared();
    let f = d2.dot(r);
    const TINY: f32 = 1e-12;
    let (s, t) = if a <= TINY && e <= TINY {
        (0.0, 0.0)
    } else if a <= TINY {
        (0.0, (f / e).clamp(0.0, 1.0))
    } else {
        let c = d1.dot(r);
        if e <= TINY {
            ((-c / a).clamp(0.0, 1.0), 0.0)
        } else {
            let b = d1.dot(d2);
            let denom = a * e - b * b;
            let mut s = if denom > TINY {
                ((b * f - c * e) / denom).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let mut t = (b * s + f) / e;
            if t < 0.0 {
                t = 0.0;
                s = (-c / a).clamp(0.0, 1.0);
            } else if t > 1.0 {
                t = 1.0;
                s = ((b - c) / a).clamp(0.0, 1.0);
            }
            (s, t)
        }
    };
    (p0 + d1 * s).distance(q0 + d2 * t)
}
