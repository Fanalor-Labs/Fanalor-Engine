//! What a particle is at a point in its life: how far through it, and its
//! size, pace and colour there, from an emitter's ranges and curves.
//!
//! Functions of the values alone, with no emitter and no position in them,
//! so particles of either dimension answer the same.

use crate::curve::Curve;
use crate::gradient::Gradient;

/// How far through a life of `lifetime` seconds a particle `age` seconds
/// old is: `0` at birth to `1` at death, and `1` for a life of no length.
pub(crate) fn progress(age: f32, lifetime: f32) -> f32 {
    if lifetime > 0.0 {
        (age / lifetime).clamp(0.0, 1.0)
    } else {
        1.0
    }
}

/// The `size` range blended, times `curve`, `t` of the way through a life.
pub(crate) fn size(size: (f32, f32), curve: Option<&Curve>, t: f32) -> f32 {
    lerp(size.0, size.1, t) * factor(curve, t)
}

/// What a curve multiplies by, `t` of the way through a life: `1` without
/// one.
pub(crate) fn factor(curve: Option<&Curve>, t: f32) -> f32 {
    curve.map_or(1.0, |curve| curve.sample(t))
}

/// Linear RGBA `t` of the way through a life, before any alpha curve: the
/// gradient, or `start` to `end` without one or when it has no stop.
pub(crate) fn color(
    start: [f32; 4],
    end: [f32; 4],
    gradient: Option<&Gradient>,
    t: f32,
) -> [f32; 4] {
    gradient
        .and_then(|gradient| gradient.sample(t))
        .unwrap_or_else(|| std::array::from_fn(|i| lerp(start[i], end[i], t)))
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
