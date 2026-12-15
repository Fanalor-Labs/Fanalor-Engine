//! A rotation in six bytes: the smallest three of its quaternion's
//! components.
//!
//! Glenn Fiedler's snapshot compression (Gaffer On Games, "Snapshot
//! Compression"): of a unit quaternion's four components, the largest in
//! magnitude follows from the other three (`1 − a² − b² − c²`), and those
//! three are each within ±1/√2 — a second component larger than that would
//! make the sum of squares pass one. So the index of the largest goes in 2
//! bits and the three others in 15 bits each, 47 bits in six bytes.
//!
//! **Canonical**: `q` and `−q` are one rotation, and one rotation is one
//! byte string — the largest component is made positive before it is
//! dropped, a tie goes to the lower index, and `0.0` and `−0.0` are one
//! level. An entity whose rotation is unchanged is unchanged on the wire,
//! so replication's delta, which compares bytes, does not resend it when a
//! solver hands back the same turn with the opposite sign.
//!
//! The levels are symmetric about zero (−16 383 to 16 383, 15 bits), so a
//! zero component is exactly zero and the identity, or a turn about one
//! axis, has no error in its other components.
//!
//! **The error**: ≤ 1.5 × 10⁻⁴ rad (0.0086°); worst found 1.498 × 10⁻⁴.
//! A level is 1/√2 ÷ 16 383 ≈ 4.32 × 10⁻⁵. Rounded to the nearest, each
//! kept component `aᵢ` is off by an `eᵢ` of at most half a level `h`, and the
//! largest `d`, rebuilt from them, by `Σ aᵢ eᵢ / d` to first order — at
//! most `3h`, since no `aᵢ` passes `d`. The error vector is then at most
//! `h√(3 + 9)` long and the angle twice that: √12 levels ≈ 1.4951 × 10⁻⁴
//! rad, reached where all four components are ½ and the three kept are
//! each half a level off the same way. The worst found,
//! 1.4980 × 10⁻⁴ at `(0.49995548, 0.49995548, 0.49969652, 0.50039226)`
//! (pinned in `tests.rs`), passes that by 0.2 %: not the second-order
//! terms (a few 10⁻⁵ of it) but `f32`. Encoding normalises and scales to
//! levels in `f32`, so a component within about a thousandth of a level
//! of a half can be rounded to the farther level (there, 11 583.4989
//! levels exactly, rounded to 11 584), and decoding adds about 10⁻⁷ rad.
//! A crude bound on that rounding allows a few tenths of a percent more,
//! so 1.5 × 10⁻⁴ is measured, not proven: nudging that worst case's
//! components by a few hundred ulps each, three million times, found
//! nothing past 1.499 × 10⁻⁴.

use std::fmt;

use fanalor_render::glam::Quat;

/// The levels either side of zero a component is rounded to: 15 bits hold
/// `2 × 16 383 + 1` of them.
const LEVELS: f32 = 16_383.0;

/// The largest a component other than the largest may be.
const RANGE: f32 = std::f32::consts::FRAC_1_SQRT_2;

/// The fifteen bits of one component.
const COMPONENT: u64 = (1 << 15) - 1;

/// A unit quaternion as its smallest three components: 2 bits naming the
/// largest, 15 bits for each of the others, big-endian in six bytes, the
/// top bit clear.
///
/// Serialised as its six bytes. A byte string the encoder cannot write —
/// the spare bit set, a component past its last level — does not decode:
/// replication drops the value rather than guess.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "[u8; 6]", into = "[u8; 6]")]
pub struct SmallestThree([u8; 6]);

/// Six bytes that are not a [`SmallestThree`].
///
/// Non-exhaustive: a 0.6.x patch may give it a field, so outside this crate
/// it is only received, never made (stage 173b,
/// docs/decisions/173b-from-0-6-a-patch-keeps-the-api.md):
///
/// ```compile_fail
/// use fanalor_scene::transform3d::wire::NotSmallestThree as S;
///
/// fn made() -> S {
///     S
/// }
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct NotSmallestThree;

impl fmt::Display for NotSmallestThree {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "six bytes that are not a smallest-three rotation")
    }
}

impl std::error::Error for NotSmallestThree {}

impl SmallestThree {
    /// The identity rotation's encoding.
    pub const IDENTITY: Self = Self::pack(3, [LEVELS as u16; 3]);

    /// `rotation`, canonicalised and rounded. Normalised first; one that
    /// cannot be (zero, or not finite) is the identity — the caller warns.
    pub fn encode(rotation: Quat) -> Self {
        if !rotation.is_finite() || rotation.length_squared() == 0.0 {
            return Self::IDENTITY;
        }
        let q = rotation.normalize().to_array();
        let mut largest = 0;
        for i in 1..4 {
            if q[i].abs() > q[largest].abs() {
                largest = i;
            }
        }
        let sign = if q[largest] < 0.0 { -1.0 } else { 1.0 };
        let mut levels = [0; 3];
        for (slot, value) in levels
            .iter_mut()
            .zip(q.iter().enumerate().filter(|(i, _)| *i != largest))
        {
            *slot = level(value.1 * sign);
        }
        Self::pack(largest as u8, levels)
    }

    /// The unit quaternion this encodes.
    pub fn decode(self) -> Quat {
        let (largest, levels) = self.unpack();
        let small = levels.map(|level| (level as f32 - LEVELS) / LEVELS * RANGE);
        let rest = small.iter().map(|v| v * v).sum::<f32>();
        let mut q = [0.0; 4];
        let mut others = small.into_iter();
        for (i, slot) in q.iter_mut().enumerate() {
            *slot = if i == largest {
                (1.0 - rest).max(0.0).sqrt()
            } else {
                others.next().unwrap_or_default()
            };
        }
        Quat::from_array(q).normalize()
    }

    /// The six bytes, as they travel.
    pub fn bytes(self) -> [u8; 6] {
        self.0
    }

    /// The index and three levels, laid out in six bytes.
    const fn pack(largest: u8, levels: [u16; 3]) -> Self {
        let bits = ((largest as u64 & 3) << 45)
            | ((levels[0] as u64 & COMPONENT) << 30)
            | ((levels[1] as u64 & COMPONENT) << 15)
            | (levels[2] as u64 & COMPONENT);
        let b = bits.to_be_bytes();
        Self([b[2], b[3], b[4], b[5], b[6], b[7]])
    }

    /// The index of the largest component and the others' levels.
    fn unpack(self) -> (usize, [u16; 3]) {
        let bits = self.bits();
        let level = |shift: u32| ((bits >> shift) & COMPONENT) as u16;
        (
            ((bits >> 45) & 3) as usize,
            [level(30), level(15), level(0)],
        )
    }

    fn bits(self) -> u64 {
        let [a, b, c, d, e, f] = self.0;
        u64::from_be_bytes([0, 0, a, b, c, d, e, f])
    }
}

/// `value`, within ±[`RANGE`], as one of the levels, stored offset to be
/// unsigned: `0` is −1/√2, [`LEVELS`] is zero, `2 × LEVELS` is +1/√2.
fn level(value: f32) -> u16 {
    let signed = (value / RANGE * LEVELS).round().clamp(-LEVELS, LEVELS);
    // `round` keeps −0.0's sign; adding the offset folds it into zero's
    // level all the same.
    (signed + LEVELS) as u16
}

impl TryFrom<[u8; 6]> for SmallestThree {
    type Error = NotSmallestThree;

    fn try_from(bytes: [u8; 6]) -> Result<Self, Self::Error> {
        let read = Self(bytes);
        let (_, levels) = read.unpack();
        let spare = read.bits() >> 47 != 0;
        if spare || levels.iter().any(|&l| f32::from(l) > 2.0 * LEVELS) {
            return Err(NotSmallestThree);
        }
        Ok(read)
    }
}

impl From<SmallestThree> for [u8; 6] {
    fn from(rotation: SmallestThree) -> Self {
        rotation.0
    }
}
