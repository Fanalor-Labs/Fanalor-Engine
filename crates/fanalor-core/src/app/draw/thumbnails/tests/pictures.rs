//! The pictures drawn on the CPU: a sound's waveform, a sky panorama
//! tone-mapped small, a font's "Aa".

use std::path::Path;

use fanalor_assets::AssetPath;
use fanalor_render::render3d::Panorama;
use fanalor_testkit::synth::{sine, wav_mono16};

use crate::app::draw::thumbnails::pixels::CARD;
use crate::app::draw::thumbnails::{face, sky, waveform, SIZE};

/// The sample rate the test sound is written at.
const RATE: u32 = 48_000;

#[test]
fn a_sine_at_half_scale_peaks_at_half_in_every_column() {
    let root = fanalor_testkit::scratch_root();
    let samples: Vec<f64> = (0..RATE)
        .map(|n| 0.5 * sine(440.0 * f64::from(n) / f64::from(RATE)))
        .collect();
    std::fs::write(root.join("tone.wav"), wav_mono16(&samples, RATE)).expect("written");
    let path = AssetPath::new("tone.wav").expect("valid");

    let clip = waveform::read(root.path(), &path).expect("decoded");
    let peaks = waveform::peaks(&clip, SIZE as usize);
    assert_eq!(peaks.len(), SIZE as usize);
    for (column, peak) in peaks.iter().enumerate() {
        assert!((peak - 0.5).abs() <= 0.02, "column {column}: {peak}");
    }
    let picture = waveform::picture(&clip);
    assert_eq!(picture.len(), (SIZE * SIZE * 4) as usize);
    for x in 0..SIZE {
        let drawn = waveform::drawn_peak(&picture, x);
        assert!((drawn - 0.5).abs() <= 0.02, "column {x} drawn at {drawn}");
    }
}

#[test]
fn a_sky_is_exposed_for_its_own_light_and_letterboxed() {
    let sky_at = |light: f32| {
        let panorama = Panorama::new(16, 8, vec![[light; 3]; 16 * 8]).expect("a panorama");
        sky::of(&panorama)
    };
    let dim = sky_at(0.05);
    let bright = sky_at(500.0);
    let pixel = |rgba: &[u8], x: u32, y: u32| {
        let at = ((y * SIZE + x) * 4) as usize;
        [rgba[at], rgba[at + 1], rgba[at + 2], rgba[at + 3]]
    };
    let middle = pixel(&dim, SIZE / 2, SIZE / 2);
    assert_eq!(middle[3], 255);
    assert!((60..=200).contains(&middle[1]), "mid-grey, not {middle:?}");
    for (x, y) in [
        (0, SIZE / 2),
        (SIZE / 2, SIZE / 2),
        (SIZE - 1, SIZE * 3 / 8),
    ] {
        let (a, b) = (pixel(&dim, x, y), pixel(&bright, x, y));
        assert!(
            (0..3).all(|i| a[i].abs_diff(b[i]) <= 2),
            "a sky ten thousand times brighter reads the same: {a:?} {b:?}"
        );
    }
    assert_eq!(pixel(&dim, SIZE / 2, SIZE / 4 - 1)[3], 0, "above it, clear");
    assert_eq!(pixel(&dim, SIZE / 2, SIZE * 3 / 4)[3], 0, "below it, clear");
}

#[test]
fn a_font_shows_aa_in_its_face_on_a_card() {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
    let path = AssetPath::new("fonts/Ubuntu-Light.ttf").expect("valid");
    let picture = face::picture(&assets, &path).expect("drawn");
    let inked = picture
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[0] > 200 && p[1] > 200 && p[3] == 255)
        .count();
    let total = (SIZE * SIZE) as usize;
    assert!(inked > total / 50 && inked < total / 2, "{inked} inked");
    assert_eq!(picture[..4], CARD, "its corner is the card");

    let broken = fanalor_testkit::scratch_root();
    std::fs::write(broken.join("bad.ttf"), b"not a font").expect("written");
    let bad = AssetPath::new("bad.ttf").expect("valid");
    assert!(
        face::picture(broken.path(), &bad).is_err(),
        "said, not drawn"
    );
}
