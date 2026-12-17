//! A sound's loudness across its length, read a packet at a time: what a
//! waveform picture is drawn from (the editor's thumbnails, stage 183),
//! in memory for its columns, never for the sound.

use std::fs::File;
use std::path::Path;

use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::io::MediaSourceStream;

use super::{open, Opened};
use crate::error::AudioError;

/// Frames a peak is kept for while the length is not known: folded into
/// columns at the end. An hour at 48 kHz keeps 169 thousand.
const BLOCK: u64 = 1024;

/// The loudest sample in each of `columns` equal spans of the sound at
/// `path`, on any channel, `0..=1`; each frame counts in one span. Decoded
/// a packet at a time — an hour of music takes the columns' memory, not
/// the hour's. A span no frame falls in (a sound shorter than `columns`
/// frames) is 0.
pub fn peaks(path: &Path, columns: usize) -> Result<Vec<f32>, AudioError> {
    let file = File::open(path).map_err(|source| AudioError::Read {
        path: path.to_owned(),
        source,
    })?;
    let Opened {
        mut reader,
        mut decoder,
        track_id,
        frames,
        ..
    } = open(
        MediaSourceStream::new(Box::new(file), Default::default()),
        path,
    )?;
    let mut fold = Fold::new(columns, frames.filter(|&n| n > 0));
    let mut scratch: Vec<f32> = Vec::new();
    loop {
        let packet = match reader.next_packet() {
            Ok(Some(packet)) => packet,
            // The end, or a chained stream (`decode` keeps what decoded).
            Ok(None) | Err(SymphoniaError::ResetRequired) => break,
            Err(source) => {
                return Err(AudioError::Decode {
                    path: path.to_owned(),
                    source: Box::new(source),
                })
            }
        };
        if packet.track_id != track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(decoded) => decoded,
            Err(SymphoniaError::IoError(_)) | Err(SymphoniaError::DecodeError(_)) => continue,
            Err(source) => {
                return Err(AudioError::Decode {
                    path: path.to_owned(),
                    source: Box::new(source),
                })
            }
        };
        let channels = decoded.spec().channels().count().max(1);
        decoded.copy_to_vec_interleaved(&mut scratch);
        for frame in scratch.chunks(channels) {
            fold.push(frame.iter().fold(0.0f32, |peak, s| peak.max(s.abs())));
        }
    }
    Ok(fold.finish())
}

/// Peaks folded into columns as frames arrive: straight into them when
/// the length is known, into [`BLOCK`]s to fold at the end when not.
struct Fold {
    columns: Vec<f32>,
    /// The length the container declared.
    frames: Option<u64>,
    /// Each block's peak, while the length is not known.
    blocks: Vec<f32>,
    /// Frames pushed so far.
    seen: u64,
}

impl Fold {
    fn new(columns: usize, frames: Option<u64>) -> Self {
        Self {
            columns: vec![0.0; columns],
            frames,
            blocks: Vec::new(),
            seen: 0,
        }
    }

    /// One frame's loudest sample.
    fn push(&mut self, peak: f32) {
        let peak = peak.min(1.0);
        let frame = self.seen;
        self.seen += 1;
        match self.frames {
            Some(frames) => {
                let count = self.columns.len() as u64;
                // Past the length declared (a container that undercounts):
                // the last column.
                let column = (u128::from(frame) * u128::from(count) / u128::from(frames))
                    .min(u128::from(count.saturating_sub(1)));
                if let Some(at) = self.columns.get_mut(column as usize) {
                    *at = at.max(peak);
                }
            }
            None => {
                let block = (frame / BLOCK) as usize;
                if block == self.blocks.len() {
                    self.blocks.push(0.0);
                }
                if let Some(at) = self.blocks.get_mut(block) {
                    *at = at.max(peak);
                }
            }
        }
    }

    /// The columns; blocks folded by where each starts.
    fn finish(mut self) -> Vec<f32> {
        if self.frames.is_none() && self.seen > 0 {
            let count = self.columns.len() as u128;
            for (block, peak) in self.blocks.iter().enumerate() {
                let start = block as u128 * u128::from(BLOCK);
                let column = (start * count / u128::from(self.seen)).min(count.saturating_sub(1));
                if let Some(at) = self.columns.get_mut(column as usize) {
                    *at = at.max(*peak);
                }
            }
        }
        self.columns
    }
}

#[cfg(test)]
mod tests {
    use fanalor_testkit::synth::wav_mono16;

    use super::*;

    /// A sound whose column `c` of 8 is a square wave at `(c + 1) / 8`.
    fn stairs(frames_per_column: usize) -> Vec<f64> {
        (0..8)
            .flat_map(|c| {
                (0..frames_per_column).map(move |i| {
                    let level = f64::from(c + 1) / 8.0;
                    if i % 2 == 0 {
                        level
                    } else {
                        -level
                    }
                })
            })
            .collect()
    }

    #[test]
    fn each_column_is_its_spans_loudest_whatever_the_length_is_known_as() {
        let root = fanalor_testkit::scratch_root();
        let path = root.join("stairs.wav");
        std::fs::write(&path, wav_mono16(&stairs(3000), 8000)).expect("written");

        let read = peaks(&path, 8).expect("decoded");
        for (c, peak) in read.iter().enumerate() {
            let want = (c + 1) as f32 / 8.0;
            assert!((peak - want).abs() < 1e-3, "column {c}: {peak}, not {want}");
        }

        // The same frames folded with no length known: blocks of 1024
        // frames, each column's start block taking its peak.
        let mut fold = Fold::new(8, None);
        for sample in stairs(3 * 1024) {
            fold.push(sample.abs() as f32);
        }
        let blocks = fold.finish();
        for (c, peak) in blocks.iter().enumerate() {
            let want = (c + 1) as f32 / 8.0;
            assert!((peak - want).abs() < 1e-6, "column {c}: {peak}, not {want}");
        }
    }

    #[test]
    fn a_frame_past_the_declared_length_lands_in_the_last_column() {
        let mut fold = Fold::new(4, Some(4));
        for peak in [0.1, 0.2, 0.3, 0.4, 0.9] {
            fold.push(peak);
        }
        assert_eq!(fold.finish(), [0.1, 0.2, 0.3, 0.9]);
    }
}
