//! A font's thumbnail: "Aa" in its face, rasterized on the CPU.

use std::path::Path;

use fanalor_assets::{AssetPath, Font};

use super::pixels::{blend, card};
use super::SIZE;

/// What a face is shown by.
const SAMPLE: &str = "Aa";

/// The letters' colour.
const INK: [u8; 3] = [236, 236, 240];

/// The widest the sample may be, in pixels: the picture less a margin.
const ROOM: f32 = (SIZE - 16) as f32;

/// "Aa" in the face at `path` under `root`, as large as fits, in the
/// middle of the picture.
pub(super) fn picture(root: &Path, path: &AssetPath) -> Result<Vec<u8>, String> {
    let bytes = std::fs::read(root.join(path.as_str())).map_err(|e| e.to_string())?;
    let font = Font::from_bytes(bytes).map_err(str::to_owned)?;
    let face = font.face().ok_or("the file has no face")?;
    // Measured at one size, drawn at the one that fits.
    let measure = 100.0;
    let width = |px: f32| -> f32 {
        SAMPLE
            .chars()
            .map(|c| face.metrics(c, px).advance_width)
            .sum()
    };
    let px = (ROOM / width(measure).max(1.0) * measure).min(ROOM * 0.8);
    let line = face
        .horizontal_line_metrics(px)
        .map_or((px, 0.0), |m| (m.ascent, m.descent));
    let mut rgba = card(SIZE);
    // The baseline where the line's ascent and descent sit in the middle.
    let baseline = (SIZE as f32 + line.0 + line.1) / 2.0;
    let mut pen = (SIZE as f32 - width(px)) / 2.0;
    for c in SAMPLE.chars() {
        let (metrics, coverage) = face.rasterize(c, px);
        let left = (pen + metrics.xmin as f32).round() as i64;
        let top = (baseline - metrics.ymin as f32 - metrics.height as f32).round() as i64;
        for (n, &cover) in coverage.iter().enumerate() {
            let (gx, gy) = ((n % metrics.width) as i64, (n / metrics.width) as i64);
            let (x, y) = (left + gx, top + gy);
            if cover > 0 && (0..i64::from(SIZE)).contains(&x) && (0..i64::from(SIZE)).contains(&y) {
                blend(&mut rgba, (y * i64::from(SIZE) + x) as usize, INK, cover);
            }
        }
        pen += metrics.advance_width;
    }
    Ok(rgba)
}
