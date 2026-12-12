//! The courtyard's sounds, made here from `fanalor-testkit`'s synthesis
//! and committed under `assets/sounds/`: CC0 by construction, since
//! nothing but this code went into them.

use fanalor_testkit::synth::{normalized, sine, wav_mono16, Noise};

mod decoding;

/// The sounds' paths, under the asset root, and their bytes.
pub fn files() -> Vec<(String, Vec<u8>)> {
    vec![
        ("sounds/footstep.wav".to_owned(), footstep_wav()),
        ("sounds/fountain.wav".to_owned(), fountain_wav()),
    ]
}

/// The rate both sounds are written at: plenty for a thump and a splash,
/// half the bytes of 44.1 kHz.
pub const RATE: u32 = 22_050;

/// How long the footstep lasts, in samples: 0.2 s.
pub const FOOTSTEP_SAMPLES: usize = 4_410;

/// How long the fountain's loop lasts, in samples: 2 s.
pub const FOUNTAIN_SAMPLES: usize = 44_100;

/// `footstep.wav`: a heel's tap — noise band-passed to ~1–4 kHz under a
/// 1 ms attack and a ~23 ms decay, what an ear and a phone's speaker hear
/// of a step — on a soft thump — a sine falling from 120 Hz to 45 Hz
/// under a 2 ms attack and a ~60 ms decay — over a ~10 ms scuff of
/// low-passed noise, ending in silence. Mono, 16-bit, at [`RATE`].
pub fn footstep_wav() -> Vec<u8> {
    wav_mono16(&footstep(), RATE)
}

/// `fountain.wav`: water falling into a basin as a seamless loop — noise
/// with its rumble cut below ~150 Hz and rolled off from ~2 kHz by gentle
/// one-pole filters, swelling slowly by two motions that fit the loop a
/// whole number of times, with a dozen droplets ringing between 600 Hz
/// and 1.4 kHz. Mono, 16-bit, at [`RATE`].
pub fn fountain_wav() -> Vec<u8> {
    wav_mono16(&fountain(LAPS), RATE)
}

/// How many times the fountain's filters run round the loop before the
/// lap that is kept.
const LAPS: usize = 2;

/// How loud the heel's tap starts, against the thump's 1.
const TAP: f64 = 6.0;

fn footstep() -> Vec<f64> {
    let rate = f64::from(RATE);
    let attack = 44;
    let fade = 220;
    let mut noise = Noise::new(0x5EED_F007);
    let mut heel = Noise::new(0x7A9_4EE1);
    // One-pole filters at ~1 kHz (cut below) and ~4 kHz (cut above), at
    // `RATE`: 1 - e^(-2π f / RATE).
    let (mut under, mut over, mut tap) = (0.0, 0.0, TAP);
    let (mut phase, mut sweep, mut body) = (0.0, 1.0, 1.0);
    let (mut scuff, mut grit) = (0.35, 0.0);
    let mut out = Vec::with_capacity(FOOTSTEP_SAMPLES);
    for i in 0..FOOTSTEP_SAMPLES {
        let frequency = 45.0 + 75.0 * sweep;
        phase += frequency / rate;
        sweep *= 0.9985;
        let onset = if i < attack {
            i as f64 / attack as f64
        } else {
            1.0
        };
        let thump = sine(phase) * body * onset;
        body *= 0.9992;
        grit += 0.25 * (noise.next_sample() - grit);
        let rub = grit * scuff * onset;
        scuff *= 0.995;
        let x = heel.next_sample();
        under += 0.248 * (x - under);
        over += 0.68 * ((x - under) - over);
        let click = over
            * tap
            * if i < attack / 2 {
                i as f64 / (attack / 2) as f64
            } else {
                1.0
            };
        tap *= 0.998;
        let tail = FOOTSTEP_SAMPLES - 1 - i;
        let close = if tail < fade {
            tail as f64 / fade as f64
        } else {
            1.0
        };
        out.push((thump + rub + click) * close);
    }
    normalized(&mut out, 0.8);
    out
}

/// The fountain, its filters run `laps` times round the loop before the
/// lap that is kept.
fn fountain(laps: usize) -> Vec<f64> {
    let n = FOUNTAIN_SAMPLES;
    let rate = f64::from(RATE);
    let mut noise = Noise::new(0xF00D_7A17);
    let source: Vec<f64> = (0..n).map(|_| noise.next_sample()).collect();

    // The filters run round the loop and only the lap after `laps` is
    // kept: by then what the first lap started from has died away (well
    // under a 16-bit step), so the end leads into the start as any sample
    // into the next.
    let (mut wide, mut low, mut soft) = (0.0, 0.0, 0.0);
    let mut out = vec![0.0; n];
    for lap in 0..=laps {
        for (i, &x) in source.iter().enumerate() {
            wide += 0.35 * (x - wide);
            low += 0.04 * (x - low);
            soft += 0.5 * ((wide - low) - soft);
            if lap == laps {
                out[i] = soft;
            }
        }
    }

    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f64 / n as f64;
        *sample *= 0.75 + 0.15 * sine(3.0 * t) + 0.10 * sine(7.0 * t + 0.3);
    }

    // Droplets, each tail wrapped round the end so the loop still meets.
    let tail = 660;
    for _ in 0..12 {
        let at = ((noise.next_sample() + 1.0) * 0.5 * n as f64) as usize % n;
        let frequency = 1_000.0 + 400.0 * noise.next_sample();
        let loud = 0.12 + 0.06 * noise.next_sample();
        let mut ring = loud;
        for k in 0..tail {
            out[(at + k) % n] += sine(frequency * k as f64 / rate) * ring;
            ring *= 0.993;
        }
    }

    normalized(&mut out, 0.6);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steps(wav: &[u8]) -> Vec<i16> {
        wav[44..]
            .chunks(2)
            .map(|b| i16::from_le_bytes([b[0], b[1]]))
            .collect()
    }

    #[test]
    fn the_footstep_is_short_and_ends_in_silence() {
        let steps = steps(&footstep_wav());
        assert_eq!(steps.len(), FOOTSTEP_SAMPLES);
        assert!(steps.len() as f64 / f64::from(RATE) < 0.3);
        assert_eq!(steps[0], 0, "starts from silence");
        assert_eq!(*steps.last().expect("samples"), 0, "and ends there");
        let peak = steps
            .iter()
            .map(|s| s.unsigned_abs())
            .max()
            .expect("samples");
        assert!(
            (26_000..=26_300).contains(&peak),
            "0.8 of full scale: {peak}"
        );
    }

    #[test]
    fn the_fountain_loops_without_a_seam() {
        let steps = steps(&fountain_wav());
        assert_eq!(steps.len(), FOUNTAIN_SAMPLES);
        let jump = |a: i16, b: i16| (i32::from(a) - i32::from(b)).abs();
        let largest = steps
            .windows(2)
            .map(|w| jump(w[0], w[1]))
            .max()
            .expect("samples");
        let seam = jump(steps[steps.len() - 1], steps[0]);
        assert!(
            seam <= largest / 2,
            "the end into the start ({seam}) is an ordinary step (largest {largest})"
        );
        // The filters had settled: one more lap changes nothing a 16-bit
        // file can hold.
        assert_eq!(
            wav_mono16(&fountain(LAPS + 1), RATE),
            fountain_wav(),
            "one lap more is the same file"
        );
    }
}
