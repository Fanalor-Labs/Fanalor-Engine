//! A sound's thumbnail: its waveform, a column of peaks across the
//! picture — Godot's audio preview, decoded on the CPU.

use std::path::Path;

use fanalor_assets::{AssetPath, ClipSettings};
use fanalor_audio::Clip;

use super::pixels::{blend, card};
use super::SIZE;

/// The waveform's colour.
const WAVE: [u8; 3] = [140, 196, 255];

/// Rows from the middle to a full-scale peak: the picture's half, less a
/// margin.
const HALF: f32 = (SIZE / 2 - 4) as f32;

/// The sound at `path` under `root` decoded whole: the file, or the one a
/// clip's settings (`*.clip.ron`) name — streamed or not, as its waveform
/// is the file's.
pub(super) fn read(root: &Path, path: &AssetPath) -> Result<Clip, String> {
    let sound = if fanalor_assets::watch::is_clip_settings(path.as_str()) {
        let text = std::fs::read_to_string(root.join(path.as_str())).map_err(|e| e.to_string())?;
        ClipSettings::parse(&text)?.file
    } else {
        path.clone()
    };
    fanalor_audio::decode(&root.join(sound.as_str())).map_err(|e| e.to_string())
}

/// The loudest a sample is in each of `columns` equal spans of `clip`, on
/// any channel, `0..=1`: none for a clip with no frames.
pub(super) fn peaks(clip: &Clip, columns: usize) -> Vec<f32> {
    let frames = clip.frames();
    let channels = usize::from(clip.channels()).max(1);
    let samples = clip.samples();
    (0..columns)
        .map(|column| {
            let from = frames * column / columns;
            let to = (frames * (column + 1) / columns).max(from + 1).min(frames);
            samples
                .get(from * channels..to * channels)
                .unwrap_or(&[])
                .iter()
                .fold(0.0f32, |peak, s| peak.max(s.abs()))
                .min(1.0)
        })
        .collect()
}

/// `clip`'s waveform, [`SIZE`] a side: each column a bar from the middle
/// up and down to its peak ([`peaks`]), a full-scale peak [`HALF`] rows
/// each way.
pub(super) fn picture(clip: &Clip) -> Vec<u8> {
    let mut rgba = card(SIZE);
    let middle = (SIZE / 2) as f32;
    for (x, peak) in peaks(clip, SIZE as usize).into_iter().enumerate() {
        // At least the middle row, so silence still reads as a line.
        let reach = (peak * HALF).max(0.5);
        let (top, bottom) = (middle - reach, middle + reach);
        for y in 0..SIZE {
            let (row_top, row_bottom) = (y as f32, y as f32 + 1.0);
            let cover = (row_bottom.min(bottom) - row_top.max(top)).clamp(0.0, 1.0);
            if cover > 0.0 {
                let index = y as usize * SIZE as usize + x;
                blend(&mut rgba, index, WAVE, (cover * 255.0).round() as u8);
            }
        }
    }
    rgba
}

/// The peak a picture's column `x` shows: how far its bar reaches from the
/// middle, over [`HALF`] — the waveform read back as a test reads it.
#[cfg(test)]
pub(super) fn drawn_peak(rgba: &[u8], x: u32) -> f32 {
    let card = super::pixels::CARD;
    let covered: f32 = (0..SIZE)
        .map(|y| {
            let at = ((y * SIZE + x) * 4) as usize;
            // How far the pixel is from the card towards the wave, by its
            // green channel, in linear light.
            let lin = super::pixels::to_linear;
            let (c, w, p) = (lin(card[1]), lin(WAVE[1]), lin(rgba[at + 1]));
            ((p - c) / (w - c)).clamp(0.0, 1.0)
        })
        .sum();
    covered / 2.0 / HALF
}
