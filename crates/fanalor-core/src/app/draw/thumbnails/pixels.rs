//! A thumbnail's pixels: 8-bit sRGB RGBA, alpha straight as a PNG keeps
//! it, converted from what a draw reads back and into what egui blends.

/// sRGB-encoded `byte` as linear light.
pub(super) fn to_linear(byte: u8) -> f32 {
    let s = f32::from(byte) / 255.0;
    if s <= 0.040_45 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}

/// Linear light `c` sRGB-encoded, rounded to a byte; out of `0..=1`
/// clamped, NaN as none.
pub(super) fn to_srgb(c: f32) -> u8 {
    let c = if c.is_nan() { 0.0 } else { c.clamp(0.0, 1.0) };
    let s = if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    (s * 255.0).round() as u8
}

/// A picture drawn alone (`App::draw_side_world`) — premultiplied by its
/// alpha in linear light, then sRGB-encoded — with its alpha made
/// straight, as a PNG keeps it.
pub(super) fn unpremultiply(rgba: &mut [u8]) {
    for pixel in rgba.as_chunks_mut::<4>().0 {
        let alpha = f32::from(pixel[3]) / 255.0;
        if alpha <= 0.0 {
            pixel[..3].fill(0);
            continue;
        }
        for channel in &mut pixel[..3] {
            *channel = to_srgb(to_linear(*channel) / alpha);
        }
    }
}

/// A straight-alpha picture premultiplied as egui blends one: in its
/// encoded values, as `Color32::from_rgba_unmultiplied` does.
pub(super) fn premultiply_for_ui(rgba: &mut [u8]) {
    for pixel in rgba.as_chunks_mut::<4>().0 {
        let alpha = u32::from(pixel[3]);
        for channel in &mut pixel[..3] {
            *channel = ((u32::from(*channel) * alpha + 127) / 255) as u8;
        }
    }
}

/// What a picture drawn on the CPU — a waveform, a face — lies on:
/// opaque, dark enough that light marks read on it in either theme.
pub(super) const CARD: [u8; 4] = [38, 40, 46, 255];

/// A `side` × `side` picture of [`CARD`].
pub(super) fn card(side: u32) -> Vec<u8> {
    CARD.repeat((side * side) as usize)
}

/// Lays `color` over the pixel at `index` of a straight-alpha opaque
/// picture with coverage `cover` (`0..=255`), blended in linear light.
pub(super) fn blend(rgba: &mut [u8], index: usize, color: [u8; 3], cover: u8) {
    let Some(pixel) = rgba.get_mut(index * 4..index * 4 + 4) else {
        return;
    };
    let a = f32::from(cover) / 255.0;
    for (channel, &over) in pixel[..3].iter_mut().zip(&color) {
        let mixed = to_linear(*channel) * (1.0 - a) + to_linear(over) * a;
        *channel = to_srgb(mixed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_byte_survives_the_trip_through_linear_light() {
        for byte in 0..=255u8 {
            assert_eq!(to_srgb(to_linear(byte)), byte);
        }
    }

    #[test]
    fn a_half_covered_pixel_is_its_colour_again_once_straight() {
        // A colour drawn at half coverage: half its linear light, encoded.
        let colour = [200u8, 100, 30];
        let mut rgba: Vec<u8> = colour
            .iter()
            .map(|&c| to_srgb(to_linear(c) * 0.5))
            .chain([128])
            .collect();
        unpremultiply(&mut rgba);
        for (got, want) in rgba[..3].iter().zip(colour) {
            assert!(got.abs_diff(want) <= 1, "{rgba:?} for {colour:?}");
        }
        let mut clear = vec![9, 9, 9, 0];
        unpremultiply(&mut clear);
        assert_eq!(clear, [0, 0, 0, 0]);
    }
}
