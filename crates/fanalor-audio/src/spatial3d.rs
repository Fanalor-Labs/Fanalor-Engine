//! Where a sound is in a 3D world, turned into how it is mixed.
//!
//! [`spatial`](crate::spatial)'s twin for a source and a listener placed by
//! `Transform3D`s, and the same shape: no state, plain `f32`s, the caller
//! knowing where both are. The caller hands over the source's offset **in
//! the listener's frame** — the world offset turned by the inverse of the
//! listener's rotation, never scaled by it — so this knows the engine's
//! convention for ears and nothing about the scene: right is +X, up +Y,
//! forward −Z (glTF's, and the camera's: a listener looks where the entity
//! it hangs off looks).
//!
//! **Distance** goes through the same curve as 2D
//! ([`spatial::attenuation`](crate::spatial::attenuation)): full volume at
//! the listener, exactly silent at the source's `range`. A scene with both
//! dimensions in it hears a sound fade the same way in either.
//!
//! **Pan** is from the direction, not the distance: the sine of the angle
//! between the source and the listener's median plane (the plane through
//! its up and forward), which is the unit direction's x. Straight ahead,
//! behind, above and below are centred; due right is hard right. The
//! mixer turns it into gains by its equal-power law
//! ([`PlayParams::gains`](crate::PlayParams::gains)), so a sound circling
//! the listener does not swell as it crosses the middle.
//!
//! **Behind is panned by its side, not flipped.** Front and back carry no
//! interaural difference — two speakers cannot say which — so a source
//! behind and to the right pans right exactly as far as its mirror image
//! in front does. An azimuth mapped straight onto the pan (−90°..90° as
//! −1..1) would run past ±1 behind the listener and wrap a source behind
//! the right ear to the left one; the sine cannot.
//!
//! No head model: no filtering for behind or above (HRTF), no Doppler, no
//! panning strength below hard — Godot's and Unity's defaults are the same
//! plain pan.

use crate::spatial;

/// How loud a source at `offset` from the listener is, given its `range`.
///
/// [`spatial::attenuation`] over the 3D distance: `1.0` at the listener,
/// exactly `0.0` at `range` and beyond. A `range` of zero or less is "not
/// positional", heard at full volume anywhere — as in 2D. An offset that is
/// not a number is silent: a source whose transform went to NaN must drop
/// out of the mix, not poison it.
pub fn attenuation(offset: [f32; 3], range: f32) -> f32 {
    spatial::attenuation(length(offset), range)
}

/// Where a source at `local` — its offset in the listener's frame, right
/// +X, up +Y, forward −Z — sits between the ears, as
/// [`PlayParams::pan`](crate::PlayParams::pan)'s `-1.0` to `1.0`.
///
/// The unit direction's x: due right is `1.0`, due left `-1.0`, ahead,
/// behind, above and below `0.0`. Centred for a source on the listener
/// (no direction to take), for a `range` of zero or less (not positional,
/// as in 2D) and for anything that is not a number.
pub fn pan(local: [f32; 3], range: f32) -> f32 {
    if !range.is_finite() || range <= 0.0 {
        return 0.0;
    }
    match scaled(local) {
        Some((_, unit)) => unit[0].clamp(-1.0, 1.0),
        None => 0.0,
    }
}

/// The length of `v`; NaN for a vector holding one, which
/// [`spatial::attenuation`] hears as silence.
fn length(v: [f32; 3]) -> f32 {
    if v.iter().any(|c| !c.is_finite()) {
        return f32::NAN;
    }
    scaled(v).map_or(0.0, |(length, _)| length)
}

/// `v`'s length and its unit direction, `None` for a zero vector (no
/// direction to take) or one that is not a number.
///
/// Divided by its largest component before squaring, so neither a tiny
/// offset underflows to no direction nor a huge one overflows to none.
fn scaled(v: [f32; 3]) -> Option<(f32, [f32; 3])> {
    if v.iter().any(|c| !c.is_finite()) {
        return None;
    }
    let largest = v.iter().fold(0.0_f32, |m, c| m.max(c.abs()));
    if largest == 0.0 {
        return None;
    }
    let shrunk = v.map(|c| c / largest);
    let norm = shrunk.iter().map(|c| c * c).sum::<f32>().sqrt();
    Some((largest * norm, shrunk.map(|c| c / norm)))
}

#[cfg(test)]
mod tests;
