//! The courtyard sample's sounds (stage 160): the files shipped under
//! `games/courtyard/assets/sounds/` are what `fanalor-testkit`'s
//! generator writes, and they decode here into the clips they describe —
//! a short mono thump and a two-second loop.
//!
//! `regenerate_the_courtyard_sounds` writes them and is `#[ignore]`d: a
//! test run must not rewrite the tree.

use std::path::PathBuf;

use fanalor_audio::decode::decode;
use fanalor_testkit::synth::courtyard::{
    footstep_wav, fountain_wav, FOOTSTEP_SAMPLES, FOUNTAIN_SAMPLES, RATE,
};

fn sounds_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../games/courtyard/assets/sounds")
}

#[test]
#[ignore = "writes into the working tree; run with --ignored to regenerate"]
fn regenerate_the_courtyard_sounds() {
    let dir = sounds_dir();
    std::fs::create_dir_all(&dir).expect("the folder is made");
    std::fs::write(dir.join("footstep.wav"), footstep_wav()).expect("written");
    std::fs::write(dir.join("fountain.wav"), fountain_wav()).expect("written");
}

#[test]
fn the_shipped_sounds_are_what_the_generator_writes() {
    for (name, generated) in [
        ("footstep.wav", footstep_wav()),
        ("fountain.wav", fountain_wav()),
    ] {
        let shipped = std::fs::read(sounds_dir().join(name)).expect("shipped");
        assert!(
            shipped == generated,
            "{name} differs from its generator: run regenerate_the_courtyard_sounds"
        );
    }
}

#[test]
fn the_footstep_decodes_as_a_short_mono_thump() {
    let clip = decode(&sounds_dir().join("footstep.wav")).expect("decodes");
    assert_eq!(clip.channels(), 1);
    assert_eq!(clip.rate(), RATE);
    assert_eq!(clip.frames(), FOOTSTEP_SAMPLES);
    assert!(clip.duration() < 0.3, "{} s", clip.duration());
    let peak = clip.samples().iter().fold(0.0_f32, |m, s| m.max(s.abs()));
    assert!((peak - 0.8).abs() < 0.01, "peak {peak}");
    // A thump: most of its energy in its first tenth of a second.
    let energy =
        |from: usize, to: usize| -> f32 { clip.samples()[from..to].iter().map(|s| s * s).sum() };
    let tenth = RATE as usize / 10;
    let head = energy(0, tenth);
    let whole = energy(0, FOOTSTEP_SAMPLES);
    assert!(head > 0.85 * whole, "{head} of {whole}");
}

#[test]
fn the_fountain_decodes_as_a_two_second_loop() {
    let clip = decode(&sounds_dir().join("fountain.wav")).expect("decodes");
    assert_eq!(clip.channels(), 1);
    assert_eq!(clip.rate(), RATE);
    assert_eq!(clip.frames(), FOUNTAIN_SAMPLES);
    assert!((clip.duration() - 2.0).abs() < 1e-6);
    let samples = clip.samples();
    let peak = samples.iter().fold(0.0_f32, |m, s| m.max(s.abs()));
    assert!((peak - 0.6).abs() < 0.01, "peak {peak}");
    // Steady water, no gap: every quarter second carries sound.
    let quarter = RATE as usize / 4;
    for chunk in samples.chunks(quarter) {
        let rms = (chunk.iter().map(|s| s * s).sum::<f32>() / chunk.len() as f32).sqrt();
        assert!(rms > 0.05, "rms {rms}");
    }
    // Seamless: the step from its end into its start is an ordinary one.
    let largest = samples
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0_f32, f32::max);
    let seam = (samples[0] - samples[samples.len() - 1]).abs();
    assert!(seam < 0.5 * largest, "seam {seam}, largest step {largest}");
}
