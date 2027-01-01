//! A picture's bytes as the numbers that are averaged, and back.

use std::sync::LazyLock;

use glam::{Vec3, Vec4};

use crate::texture::TextureUse;

/// The weight of a texel whose alpha is 0, beside 1 for an opaque one: too
/// little to show beside any texel that is seen, and enough to give a level
/// where none is the colour that lies under it, which the sampler blends
/// into its neighbours.
const UNSEEN: f32 = 1.0 / 65_536.0;

/// The entries of [`TO_SRGB`]: a step near black, where the curve is
/// steepest, is a fortieth of a stored one.
const STEPS: usize = 65_536;

/// Linear light of each stored sRGB byte.
static TO_LINEAR: LazyLock<[f32; 256]> = LazyLock::new(|| {
    std::array::from_fn(|byte| {
        let c = byte as f64 / 255.0;
        let linear = if c <= 0.040_45 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        };
        linear as f32
    })
});

/// The sRGB byte nearest to each of [`STEPS`] amounts of linear light.
static TO_SRGB: LazyLock<Box<[u8; STEPS]>> = LazyLock::new(|| {
    let mut table = Box::new([0; STEPS]);
    for (step, byte) in table.iter_mut().enumerate() {
        let linear = step as f64 / (STEPS - 1) as f64;
        let c = if linear <= 0.003_130_8 {
            linear * 12.92
        } else {
            1.055 * linear.powf(1.0 / 2.4) - 0.055
        };
        *byte = (c * 255.0).round() as u8;
    }
    table
});

/// Stored numbers, `0..=1`.
static TO_UNIT: LazyLock<[f32; 256]> =
    LazyLock::new(|| std::array::from_fn(|byte| byte as f32 / 255.0));

/// What the channels hold while they are averaged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// Linear light, and alpha.
    Color,
    /// Linear light times a texel's weight, and the weight.
    Weighted,
    /// A vector, `-1..=1`, and alpha.
    Normal,
    /// The numbers stored.
    Data,
}

/// How one use's bytes are read and written.
#[derive(Debug)]
pub(super) struct Encoding {
    kind: Kind,
    rgb: &'static [f32; 256],
    unit: &'static [f32; 256],
}

impl Encoding {
    pub fn of(read_as: TextureUse) -> Self {
        let kind = match read_as {
            TextureUse::Color => Kind::Color,
            TextureUse::Translucent | TextureUse::CutOut { .. } => Kind::Weighted,
            TextureUse::Normal => Kind::Normal,
            TextureUse::Data => Kind::Data,
        };
        let unit: &'static [f32; 256] = &TO_UNIT;
        Self {
            kind,
            rgb: if read_as.is_color() { &TO_LINEAR } else { unit },
            unit,
        }
    }

    /// `bytes` as what is averaged, in place of what `out` held.
    pub fn decode(&self, bytes: &[u8], out: &mut Vec<Vec4>) {
        let (rgb, unit) = (self.rgb, self.unit);
        let texels = bytes.as_chunks::<4>().0.iter();
        let plain = |&[r, g, b, a]: &[u8; 4]| {
            Vec4::new(
                rgb[usize::from(r)],
                rgb[usize::from(g)],
                rgb[usize::from(b)],
                unit[usize::from(a)],
            )
        };
        out.clear();
        match self.kind {
            Kind::Color | Kind::Data => out.extend(texels.map(plain)),
            Kind::Weighted => out.extend(texels.map(|texel| {
                let weight = unit[usize::from(texel[3])] * (1.0 - UNSEEN) + UNSEEN;
                let opaque = [texel[0], texel[1], texel[2], 255];
                plain(&opaque) * weight
            })),
            Kind::Normal => out.extend(texels.map(|texel| {
                plain(texel) * Vec4::new(2.0, 2.0, 2.0, 1.0) - Vec4::new(1.0, 1.0, 1.0, 0.0)
            })),
        }
    }

    /// Adds `texels` as stored to `out`.
    pub fn encode(&self, texels: &[Vec4], out: &mut Vec<u8>) {
        match self.kind {
            Kind::Color => store(texels, out, stored_color),
            Kind::Weighted => store(texels, out, |texel| {
                let seen = texel / texel.w;
                stored_color(Vec4::new(seen.x, seen.y, seen.z, alpha_of(texel)))
            }),
            Kind::Normal => store(texels, out, |texel| {
                let unit = unit(texel.truncate()) * 0.5 + 0.5;
                stored(unit.extend(texel.w))
            }),
            Kind::Data => store(texels, out, stored),
        }
    }
}

/// Adds the four bytes `make` makes of each of `texels` to `out`.
fn store(texels: &[Vec4], out: &mut Vec<u8>, make: impl Fn(Vec4) -> [u8; 4]) {
    let start = out.len();
    out.resize(start + texels.len() * 4, 0);
    let (rows, _) = out[start..].as_chunks_mut::<4>();
    for (stored, &texel) in rows.iter_mut().zip(texels) {
        *stored = make(texel);
    }
}

/// The alpha a [`Kind::Weighted`] texel holds.
pub(super) fn alpha_of(texel: Vec4) -> f32 {
    (texel.w - UNSEEN) * (1.0 / (1.0 - UNSEEN))
}

/// Linear light and an alpha as bytes, each the nearest.
fn stored_color(texel: Vec4) -> [u8; 4] {
    let last = (STEPS - 1) as f32;
    let [r, g, b, a] = rounded(texel * Vec4::new(last, last, last, 255.0));
    let srgb = |step: u32| TO_SRGB[(step & 0xffff) as usize];
    [srgb(r), srgb(g), srgb(b), a as u8]
}

/// Numbers, `0..=1`, as bytes, each the nearest.
pub(super) fn stored(numbers: Vec4) -> [u8; 4] {
    rounded(numbers * 255.0).map(|n| n as u8)
}

/// Whole numbers nearest to `values`, each of `0..=65535`, in the low bits.
/// Added to this much, a float has no bits left for a fraction and holds
/// the whole number in its last ones: four at once, where a cast is one at
/// a time and checks its range, and a level is mostly this.
fn rounded(values: Vec4) -> [u32; 4] {
    const WHOLE: f32 = 12_582_912.0;
    (values + Vec4::splat(WHOLE)).to_array().map(f32::to_bits)
}

/// `v` at length 1; straight out of the surface where the vectors averaged
/// into it cancel out.
fn unit(v: Vec3) -> Vec3 {
    let squared = v.length_squared();
    if squared < 1e-8 {
        Vec3::Z
    } else {
        v / squared.sqrt()
    }
}
