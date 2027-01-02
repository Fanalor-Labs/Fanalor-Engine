//! A picture at another size, averaged in the numbers its reader reads: for
//! the layers of a texture, which are all of one size.

use glam::Vec4;

use super::encoding::Encoding;
use super::{is_opaque, meaning_of};
use crate::texture::{DecodedImage, TextureUse};

/// `image` at `size`, for a surface reading it as `read_as`: on a side that
/// shrinks each texel is the mean of those it covers, on one that grows it is
/// blended from the two nearest — the opposite edge's past the border, as a
/// surface repeats its textures, so a tile still meets itself. The image as
/// it is where the size is its own; empty where either has no pixels.
pub fn resized(image: &DecodedImage, size: (u32, u32), read_as: TextureUse) -> DecodedImage {
    let from = (image.width as usize, image.height as usize);
    let to = (size.0 as usize, size.1 as usize);
    let (width, height) = size;
    if (image.width, image.height) == size {
        return image.clone();
    }
    let whole = from.0 * from.1 * 4;
    if whole == 0 || to.0 * to.1 == 0 || image.rgba.len() != whole {
        return DecodedImage {
            rgba: Vec::new(),
            width,
            height,
        };
    }
    let encoding = Encoding::of(meaning_of(read_as, is_opaque(image)));
    let across: Vec<Vec<Share>> = (0..to.0).map(|x| shares(x, from.0, to.0)).collect();
    let mut texels = Vec::with_capacity(from.0);
    let mut row_at = |y: usize| -> Vec<Vec4> {
        let bytes = &image.rgba[y * from.0 * 4..][..from.0 * 4];
        encoding.decode(bytes, &mut texels);
        let sum = |shares: &Vec<Share>| shares.iter().map(|s| texels[s.of] * s.weight).sum();
        across.iter().map(sum).collect()
    };
    // The last two rows read, already as wide as they will be: a row that
    // shrinks reads each once or twice, one that grows the same two again.
    let mut kept: Vec<(usize, Vec<Vec4>)> = Vec::new();
    let mut rgba = Vec::with_capacity(to.0 * to.1 * 4);
    let mut sum = vec![Vec4::ZERO; to.0];
    for y in 0..to.1 {
        sum.fill(Vec4::ZERO);
        for share in shares(y, from.1, to.1) {
            if !kept.iter().any(|(at, _)| *at == share.of) {
                if kept.len() == 2 {
                    kept.remove(0);
                }
                kept.push((share.of, row_at(share.of)));
            }
            let row = kept.iter().find(|(at, _)| *at == share.of);
            for (sum, texel) in sum.iter_mut().zip(row.into_iter().flat_map(|(_, r)| r)) {
                *sum += *texel * share.weight;
            }
        }
        encoding.encode(&sum, &mut rgba);
    }
    DecodedImage {
        rgba,
        width,
        height,
    }
}

/// How much of a texel one of the picture before gives.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Share {
    of: usize,
    weight: f32,
}

/// What texel `at` of a side `to` long is made of on one `from` long: parts
/// of a whole, in order.
fn shares(at: usize, from: usize, to: usize) -> Vec<Share> {
    let scale = from as f64 / to as f64;
    if from <= to {
        let centre = (at as f64 + 0.5) * scale - 0.5;
        let before = centre.floor();
        let after = (centre - before) as f32;
        let wrapped = |i: f64| (i.rem_euclid(from as f64) as usize).min(from - 1);
        return vec![
            Share {
                of: wrapped(before),
                weight: 1.0 - after,
            },
            Share {
                of: wrapped(before + 1.0),
                weight: after,
            },
        ];
    }
    let (start, end) = (at as f64 * scale, (at + 1) as f64 * scale);
    (start as usize..from.min(end.ceil() as usize))
        .map(|of| {
            let covered = end.min(of as f64 + 1.0) - start.max(of as f64);
            Share {
                of,
                weight: (covered / scale) as f32,
            }
        })
        .filter(|share| share.weight > 0.0)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(width: u32, texels: &[[u8; 4]]) -> DecodedImage {
        DecodedImage {
            rgba: texels.concat(),
            width,
            height: texels.len() as u32 / width,
        }
    }

    #[test]
    fn every_texel_is_made_of_a_whole() {
        for (from, to) in [(1, 7), (7, 1), (5, 8), (8, 5), (512, 300), (300, 512)] {
            let mut given = vec![0.0; from];
            for at in 0..to {
                let shares = shares(at, from, to);
                let sum: f32 = shares.iter().map(|s| s.weight).sum();
                assert!((sum - 1.0).abs() < 1e-4, "{from} to {to}, {at}: {sum}");
                shares.iter().for_each(|s| given[s.of] += s.weight);
            }
            let fair = to as f32 / from as f32;
            assert!(
                given
                    .iter()
                    .all(|g| (g - fair).abs() < 0.51 * fair.max(1.0)),
                "{from} to {to}: {given:?}"
            );
        }
    }

    #[test]
    fn a_picture_shrinks_as_what_it_is_read_as() {
        let (black, white) = ([0, 0, 0, 255], [255; 4]);
        let checker = picture(2, &[black, white, white, black]);
        let one = |read_as| resized(&checker, (1, 1), read_as).rgba;
        assert_eq!(one(TextureUse::Color), [188, 188, 188, 255], "light");
        assert_eq!(one(TextureUse::Data), [128, 128, 128, 255], "numbers");
        // The colour under a texel nobody sees stains nothing.
        let edge = picture(2, &[[200, 0, 0, 255], [0, 255, 0, 0]]);
        let seen = resized(&edge, (1, 1), TextureUse::Translucent).rgba;
        assert!(seen[0] >= 199 && seen[1] <= 1, "{seen:?}");
        assert_eq!(seen[3], 128);
    }

    #[test]
    fn a_picture_grows_blended_and_still_meets_itself() {
        let (dark, light) = ([40, 40, 40, 255], [200, 200, 200, 255]);
        let two = picture(2, &[dark, light]);
        let four = resized(&two, (4, 2), TextureUse::Data);
        assert_eq!((four.width, four.height), (4, 2));
        let row: Vec<u8> = four.rgba.iter().step_by(4).copied().collect();
        // Each border texel leans to the other border as much as the ones
        // in the middle lean to each other.
        assert_eq!(row, [80, 80, 160, 160, 80, 80, 160, 160]);
        let same = resized(&two, (2, 1), TextureUse::Color);
        assert_eq!(same, two);
        let flat = picture(1, &[[12, 200, 90, 77]]);
        let wide = resized(&flat, (5, 3), TextureUse::Color);
        assert!(wide
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .all(|t| *t == [12, 200, 90, 77]));
    }

    #[test]
    fn a_picture_with_no_pixels_gives_none() {
        let none = DecodedImage {
            rgba: Vec::new(),
            width: 0,
            height: 4,
        };
        assert!(resized(&none, (2, 2), TextureUse::Color).rgba.is_empty());
        assert!(resized(&picture(1, &[[1; 4]]), (0, 2), TextureUse::Color)
            .rgba
            .is_empty());
    }
}
