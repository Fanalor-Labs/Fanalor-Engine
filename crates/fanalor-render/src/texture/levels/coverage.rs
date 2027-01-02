//! A cut-out's coverage: how much of it passes its cutoff, kept the same
//! from level to level.
//!
//! Averaging a leaf with the gaps around it gives an alpha under the
//! cutoff, so a tree seen from far loses its leaves. Scaling each level's
//! alpha so as many texels pass as did in the picture keeps them (Ignacio
//! Castaño's "Computing Alpha Mipmaps", what Unity's "Mip Maps Preserve
//! Coverage" does).

use glam::Vec4;

use super::encoding::alpha_of;

/// The steps a level's alphas are counted in: sixteen to each of the 255
/// stored, as an average falls between those.
const BINS: usize = 4_096;

/// A level's alphas, averaged and not yet stored: each its step, and how
/// many of each there are.
#[derive(Debug)]
pub(super) struct Alphas {
    steps: Vec<u16>,
    counted: Box<[u32; BINS]>,
}

impl Alphas {
    pub fn with_capacity(texels: usize) -> Self {
        Self {
            steps: Vec::with_capacity(texels),
            counted: Box::new([0; BINS]),
        }
    }

    pub fn extend(&mut self, texels: &[Vec4]) {
        let start = self.steps.len();
        // Added to this much a float holds the nearest whole number in its
        // last bits: several at once, where a cast is one at a time.
        const WHOLE: f32 = 12_582_912.0;
        self.steps.extend(texels.iter().map(|&texel| {
            let step = alpha_of(texel) * (BINS - 1) as f32 + WHOLE;
            (step.to_bits() & (BINS - 1) as u32) as u16
        }));
        for &step in &self.steps[start..] {
            self.counted[usize::from(step)] += 1;
        }
    }
}

/// How much of a picture passes its cutoff.
#[derive(Debug)]
pub(super) struct Coverage {
    /// The least stored alpha that passes.
    least: u8,
    /// How many of its texels do, and of how many.
    passing: u64,
    texels: u64,
}

impl Coverage {
    /// Nothing counted yet: of a cutoff at a stored alpha of `least`.
    pub fn at(least: u8) -> Self {
        Self {
            least,
            passing: 0,
            texels: 0,
        }
    }

    /// Counts a row of the picture.
    pub fn count(&mut self, row: &[u8]) {
        let texels = row.as_chunks::<4>().0;
        let passes = |texel: &[u8; 4]| u32::from(texel[3] >= self.least);
        let passing: u32 = texels.iter().map(passes).sum();
        self.passing += u64::from(passing);
        self.texels += texels.len() as u64;
    }

    /// Stores `alphas` in a level's `rgba`, scaled so that as near this
    /// much of them as can be passes; as they are wherever that does it.
    pub fn keep(&self, alphas: &Alphas, rgba: &mut [u8]) {
        let scale = self.scale(alphas);
        if scale == 1.0 {
            return;
        }
        // A cast keeps what the scale takes past 1 at 255.
        let scaled: [u8; BINS] = std::array::from_fn(|step| {
            (step as f32 / (BINS - 1) as f32 * scale * 255.0 + 0.5) as u8
        });
        let texels = rgba.as_chunks_mut::<4>().0;
        for (texel, &step) in texels.iter_mut().zip(&alphas.steps) {
            texel[3] = scaled[usize::from(step)];
        }
    }

    /// What to multiply `alphas` by.
    fn scale(&self, alphas: &Alphas) -> f32 {
        let part = self.passing as f64 / self.texels.max(1) as f64;
        let wanted = (part * alphas.steps.len() as f64).round() as usize;
        // From the most opaque down: the first `passing` of them, where a
        // cut between two alphas can leave the count nearest to `wanted`.
        // Alpha 0 is left out: no scale makes it pass.
        let mut passing = 0;
        let (mut above, mut below) = (BINS, 0);
        for bin in (1..BINS).rev() {
            let here = alphas.counted[bin] as usize;
            if here == 0 {
                continue;
            }
            let after = passing + here;
            if after.abs_diff(wanted) > passing.abs_diff(wanted) {
                below = bin;
                break;
            }
            passing = after;
            above = bin;
        }
        // The cut lies over `below` and not over `above`, which is at least
        // the next bin: as near the picture's own cutoff as that allows,
        // which is the alpha that rounds to `least`.
        let own = (f32::from(self.least) - 0.5) / 255.0 * (BINS - 1) as f32;
        own / own.clamp(below as f32 + 0.5, above as f32 - 0.5)
    }
}
