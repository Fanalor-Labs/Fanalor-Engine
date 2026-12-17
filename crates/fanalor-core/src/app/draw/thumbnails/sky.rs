//! A sky's thumbnail: its panorama made small and tone-mapped, as a
//! camera with no exposure of its own would show it.

use std::path::Path;

use fanalor_assets::AssetPath;
use fanalor_render::render3d::{Panorama, Tonemap};

use super::pixels::to_srgb;
use super::SIZE;

/// The light a panorama's average is shown at: middle grey, as an
/// automatic exposure meters.
const MIDDLE_GREY: f32 = 0.18;

/// The panorama at `path` under `root` — decoded, averaged down, exposed
/// for its own average light and tone-mapped by AgX — across the
/// picture's width, its rows at half that (a panorama is twice as wide as
/// tall), transparent above and below.
pub(super) fn picture(root: &Path, path: &AssetPath) -> Result<Vec<u8>, String> {
    let bytes = std::fs::read(root.join(path.as_str())).map_err(|e| e.to_string())?;
    let panorama = Panorama::decode_hdr(&bytes).map_err(|e| e.to_string())?;
    Ok(of(&panorama))
}

/// [`picture`] of a panorama already decoded.
pub(super) fn of(panorama: &Panorama) -> Vec<u8> {
    let (width, height) = (SIZE, SIZE / 2);
    let small = shrink(panorama, width, height);
    // The log average, so a sun a thousand times the sky does not leave
    // the rest of it black.
    let luminance = |c: &[f32; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let log_sum: f32 = small.iter().map(|c| (luminance(c) + 1e-4).ln()).sum();
    let average = (log_sum / small.len().max(1) as f32).exp();
    let exposure = if average.is_finite() && average > 0.0 {
        MIDDLE_GREY / average
    } else {
        1.0
    };
    let mut rgba = vec![0u8; (SIZE * SIZE * 4) as usize];
    let top = (SIZE - height) / 2;
    for (n, texel) in small.iter().enumerate() {
        let (x, y) = (n as u32 % width, n as u32 / width);
        let mapped = Tonemap::AgX.apply(texel.map(|c| c * exposure));
        let at = (((top + y) * SIZE + x) * 4) as usize;
        rgba[at..at + 3].copy_from_slice(&mapped.map(to_srgb));
        rgba[at + 3] = 255;
    }
    rgba
}

/// `panorama` averaged down to `width` × `height`: each texel the mean of
/// the panorama's texels it covers, at least the one under its middle.
fn shrink(panorama: &Panorama, width: u32, height: u32) -> Vec<[f32; 3]> {
    let (pw, ph) = (panorama.width(), panorama.height());
    let texels = panorama.texels();
    let mut out = Vec::with_capacity((width * height) as usize);
    for y in 0..height {
        let (y0, y1) = span(y, height, ph);
        for x in 0..width {
            let (x0, x1) = span(x, width, pw);
            let mut sum = [0.0f32; 3];
            let mut count = 0.0f32;
            for py in y0..y1 {
                for px in x0..x1 {
                    if let Some(t) = texels.get((py * pw + px) as usize) {
                        for (s, c) in sum.iter_mut().zip(t) {
                            *s += c;
                        }
                        count += 1.0;
                    }
                }
            }
            out.push(sum.map(|s| s / count.max(1.0)));
        }
    }
    out
}

/// The source rows (or columns) output row `n` of `out` covers in `of`:
/// at least one.
fn span(n: u32, out: u32, of: u32) -> (u32, u32) {
    let from = (u64::from(n) * u64::from(of) / u64::from(out)) as u32;
    let to = (u64::from(n + 1) * u64::from(of) / u64::from(out)) as u32;
    (from.min(of - 1), to.max(from + 1).min(of))
}
