//! A sound's thumbnail: its waveform, a column of peaks across the
//! picture — Godot's audio preview, decoded on the CPU.

use std::path::Path;

use fanalor_assets::{AssetPath, ClipSettings};

use super::pixels::{blend, card};
use super::SIZE;

/// The waveform's colour.
const WAVE: [u8; 3] = [140, 196, 255];

/// Rows from the middle to a full-scale peak: the picture's half, less a
/// margin.
const HALF: f32 = (SIZE / 2 - 4) as f32;

/// The loudest sample in each of the picture's columns of the sound at
/// `path` under `root` — the file, or the one a clip's settings
/// (`*.clip.ron`) name: decoded a packet at a time
/// ([`fanalor_audio::peaks`]), so a long piece of music takes the
/// columns' memory, not its own.
pub(super) fn peaks(root: &Path, path: &AssetPath) -> Result<Vec<f32>, String> {
    let sound = if fanalor_assets::watch::is_clip_settings(path.as_str()) {
        let text = std::fs::read_to_string(root.join(path.as_str())).map_err(|e| e.to_string())?;
        ClipSettings::parse(&text)?.file
    } else {
        path.clone()
    };
    fanalor_audio::peaks(&root.join(sound.as_str()), SIZE as usize).map_err(|e| e.to_string())
}

/// The waveform of `peaks`, one a column, [`SIZE`] a side: each column a
/// bar from the middle up and down to its peak, a full-scale peak
/// [`HALF`] rows each way.
pub(super) fn picture(peaks: &[f32]) -> Vec<u8> {
    let mut rgba = card(SIZE);
    let middle = (SIZE / 2) as f32;
    for (x, &peak) in peaks.iter().take(SIZE as usize).enumerate() {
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
