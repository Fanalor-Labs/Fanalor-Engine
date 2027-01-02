//! The levels made as the picture's rows are read, each level holding one
//! row of averages: none is ever whole in floats, which for a picture of
//! 2048 would be sixteen megabytes more to fill and read again.

use glam::Vec4;

use super::coverage::Alphas;
use super::encoding::Encoding;

/// One level being made from the one over it.
#[derive(Debug)]
pub(super) struct Level {
    /// The sides of the level over it, in texels.
    from: (usize, usize),
    /// Its own.
    pub width: usize,
    pub height: usize,
    /// The row under way: the texels over it, as much of each as it covers.
    row: Vec<Vec4>,
    /// Its texels as stored, a row at a time.
    pub rgba: Vec<u8>,
    /// A cut-out's alphas, kept until all are in and their scale is known.
    pub alphas: Option<Alphas>,
}

impl Level {
    /// The one under a level of `from` texels a side; a `cut_out` keeps its
    /// alphas.
    pub fn under(from: (usize, usize), cut_out: bool) -> Self {
        let (width, height) = ((from.0 / 2).max(1), (from.1 / 2).max(1));
        Self {
            from,
            width,
            height,
            row: vec![Vec4::ZERO; width],
            rgba: Vec::with_capacity(width * height * 4),
            alphas: cut_out.then(|| Alphas::with_capacity(width * height)),
        }
    }
}

/// Gives row `y` of a picture to the first of `levels`, and each row that
/// completes to the next.
pub(super) fn feed(levels: &mut [Level], encoding: &Encoding, y: usize, row: &[Vec4]) {
    let Some((level, under)) = levels.split_first_mut() else {
        return;
    };
    for part in covering(y, level.from.1).into_iter().flatten() {
        add_half(&mut level.row, row, part.weight);
        if part.last {
            encoding.encode(&level.row, &mut level.rgba);
            if let Some(alphas) = level.alphas.as_mut() {
                alphas.extend(&level.row);
            }
            feed(under, encoding, part.to, &level.row);
            level.row.fill(Vec4::ZERO);
        }
    }
}

/// Part of a texel of half a side: the texel, how much of its mean this
/// one is, and whether it is the last of those it covers.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Part {
    to: usize,
    weight: f32,
    last: bool,
}

/// What texel `at` of a side of `length` is part of at half that side: of
/// one texel where the side is even; where it is odd each covers two and a
/// bit, so every second one is shared by two.
fn covering(at: usize, length: usize) -> [Option<Part>; 2] {
    let half = length / 2;
    let whole = length as f32;
    let part = |to, weight, last| Some(Part { to, weight, last });
    if half == 0 {
        [part(0, 1.0, true), None]
    } else if length.is_multiple_of(2) {
        [part(at / 2, 0.5, at % 2 == 1), None]
    } else if at % 2 == 1 {
        [part(at / 2, half as f32 / whole, false), None]
    } else {
        let to = at / 2;
        [
            (to > 0).then(|| Part {
                to: to - 1,
                weight: to as f32 / whole,
                last: true,
            }),
            (to < half).then(|| Part {
                to,
                weight: (half - to) as f32 / whole,
                last: false,
            }),
        ]
    }
}

/// Adds `row` at half its length, times `weight`, to `sum`.
fn add_half(sum: &mut [Vec4], row: &[Vec4], weight: f32) {
    if row.len().is_multiple_of(2) {
        let half = weight * 0.5;
        for (sum, [a, b]) in sum.iter_mut().zip(row.as_chunks::<2>().0) {
            *sum += (*a + *b) * half;
        }
        return;
    }
    for (x, &texel) in row.iter().enumerate() {
        for part in covering(x, row.len()).into_iter().flatten() {
            sum[part.to] += texel * (part.weight * weight);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// On any side, each texel gives all of itself, in the proportion the
    /// side halves by, and each at half the side is whole.
    #[test]
    fn every_texel_is_covered_once_over() {
        for length in 1..40usize {
            let half = (length / 2).max(1);
            let mut whole = vec![0.0f32; half];
            let mut done = vec![0; half];
            for at in 0..length {
                let parts = covering(at, length);
                let given: f32 = parts.iter().flatten().map(|p| p.weight).sum();
                let fair = half as f32 / length as f32;
                assert!((given - fair).abs() < 1e-5, "{at} of {length}: {given}");
                for part in parts.into_iter().flatten() {
                    assert_eq!(done[part.to], 0, "nothing after the last");
                    whole[part.to] += part.weight;
                    done[part.to] += usize::from(part.last);
                }
            }
            assert!(whole.iter().all(|w| (w - 1.0).abs() < 1e-5), "{length}");
            assert!(done.iter().all(|&d| d == 1), "{length}: {done:?}");
        }
    }
}
