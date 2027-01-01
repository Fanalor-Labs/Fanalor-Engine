//! A picture's smaller levels (stage 188): what a worker adds to a
//! texture's decode, one of 2048 texels a side for each thing a surface
//! reads one as.

use fanalor_render::texture::{mip_levels, DecodedImage, TextureUse};

use super::{Bench, Outcome};
use crate::harness::{iter, measure};

const SIDE: u32 = 2048;

pub(super) fn benches() -> Vec<Bench> {
    [
        ("colour", TextureUse::Color),
        ("translucent", TextureUse::Translucent),
        ("cut-out", TextureUse::cut_out(0.5)),
        ("normal", TextureUse::Normal),
        ("data", TextureUse::Data),
    ]
    .into_iter()
    .map(|(name, read_as)| {
        Bench::new(format!("mipmaps/{SIDE}-{name}"), 30.0, move |config| {
            let image = noise();
            if mip_levels(&image, read_as).len() != SIDE.ilog2() as usize {
                return Outcome::Failed("levels are missing".to_owned());
            }
            measure(config, 1, iter(|| mip_levels(&image, read_as))).into()
        })
    })
    .collect()
}

/// Every byte its own, the alpha among them: the worst a picture can be
/// for the tables its bytes index.
fn noise() -> DecodedImage {
    let mut state = 1u32;
    let rgba = (0..SIDE * SIDE * 4)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            (state >> 9) as u8
        })
        .collect();
    DecodedImage {
        rgba,
        width: SIDE,
        height: SIDE,
    }
}
