//! Sounds synthesized in code, the same bytes on every machine: a seeded
//! noise source, a sine, and a mono 16-bit WAV writer — what the sample
//! games' in-house sounds are made from ([`courtyard`]).
//!
//! **Only `+ − × ÷` and rounding**, all exact under IEEE 754, so a shipped
//! file can be compared byte for byte with what the generator writes on
//! any platform: `f64::sin` and `f64::exp` go to the platform's maths
//! library, whose last bit differs between them. The sine here is a
//! polynomial instead, good to 10⁻⁶.

pub mod courtyard;

/// A xorshift32 noise source: the same sequence from the same seed,
/// everywhere.
#[derive(Debug, Clone)]
pub struct Noise {
    state: u32,
}

impl Noise {
    /// A source starting from `seed`; zero, which xorshift cannot leave,
    /// is taken as one.
    pub fn new(seed: u32) -> Self {
        Self { state: seed.max(1) }
    }

    /// The next sample, uniform in [−1, 1).
    pub fn next_sample(&mut self) -> f64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.state = x;
        f64::from(x) / 2_147_483_648.0 - 1.0
    }
}

/// `sin(2π · turns)`, by a polynomial: the turn folded into [−¼, ¼] and a
/// Taylor series to x¹³ there, within 10⁻⁹ of the true sine.
pub fn sine(turns: f64) -> f64 {
    // Into [−½, ½], then into [−¼, ¼] by sin(π − x) = sin(x).
    let mut t = turns - turns.round();
    if t > 0.25 {
        t = 0.5 - t;
    } else if t < -0.25 {
        t = -0.5 - t;
    }
    let x = t * 2.0 * std::f64::consts::PI;
    let x2 = x * x;
    let mut term = x;
    let mut sum = x;
    for n in 1..7 {
        let k = f64::from(2 * n);
        term = -term * x2 / (k * (k + 1.0));
        sum += term;
    }
    sum
}

/// A mono 16-bit PCM WAV of `samples` (each in [−1, 1], clamped) at
/// `rate`, rounded to the nearest step.
pub fn wav_mono16(samples: &[f64], rate: u32) -> Vec<u8> {
    let data = u32::try_from(samples.len() * 2).expect("a sample clip is far under 4 GiB");
    let mut file = Vec::with_capacity(44 + samples.len() * 2);
    file.extend_from_slice(b"RIFF");
    file.extend_from_slice(&(36 + data).to_le_bytes());
    file.extend_from_slice(b"WAVEfmt ");
    file.extend_from_slice(&16u32.to_le_bytes());
    file.extend_from_slice(&1u16.to_le_bytes()); // PCM
    file.extend_from_slice(&1u16.to_le_bytes()); // mono
    file.extend_from_slice(&rate.to_le_bytes());
    file.extend_from_slice(&(rate * 2).to_le_bytes());
    file.extend_from_slice(&2u16.to_le_bytes());
    file.extend_from_slice(&16u16.to_le_bytes());
    file.extend_from_slice(b"data");
    file.extend_from_slice(&data.to_le_bytes());
    for &sample in samples {
        let step = (sample.clamp(-1.0, 1.0) * 32_767.0).round() as i16;
        file.extend_from_slice(&step.to_le_bytes());
    }
    file
}

/// `samples` scaled so the loudest is at `peak`; silence stays silence.
pub fn normalized(samples: &mut [f64], peak: f64) {
    let loudest = samples.iter().fold(0.0_f64, |m, s| m.max(s.abs()));
    if loudest > 0.0 {
        for sample in samples {
            *sample *= peak / loudest;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_polynomial_sine_is_the_sine() {
        for i in -400..=400 {
            let turns = f64::from(i) / 97.0;
            let want = (turns * std::f64::consts::TAU).sin();
            assert!((sine(turns) - want).abs() < 1e-6, "at {turns}");
        }
    }

    #[test]
    fn noise_is_seeded_and_in_range() {
        let a: Vec<f64> = {
            let mut n = Noise::new(7);
            (0..1000).map(|_| n.next_sample()).collect()
        };
        let mut n = Noise::new(7);
        assert!(a.iter().all(|&s| s == n.next_sample()));
        assert!(a.iter().all(|s| (-1.0..1.0).contains(s)));
        let mean = a.iter().sum::<f64>() / 1000.0;
        assert!(mean.abs() < 0.1, "centred: {mean}");
    }

    #[test]
    fn a_wav_is_a_header_and_the_rounded_steps() {
        let file = wav_mono16(&[0.0, 1.0, -1.0, 2.0, 0.5], 22_050);
        assert_eq!(file.len(), 44 + 10);
        assert_eq!(&file[..4], b"RIFF");
        let steps: Vec<i16> = file[44..]
            .chunks(2)
            .map(|b| i16::from_le_bytes([b[0], b[1]]))
            .collect();
        assert_eq!(steps, vec![0, 32_767, -32_767, 32_767, 16_384]);
    }
}
