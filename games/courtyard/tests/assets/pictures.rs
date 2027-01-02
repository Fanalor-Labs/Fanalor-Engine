//! The pictures: `skies/courtyard.hdr`, the sky that lights the yard,
//! `sprites/mira.png`, the NPC's billboard, and `textures/footprint.png`.

use crate::layout::sun_direction;
use crate::noise::smooth;

/// The sky as a Radiance panorama of `width` × `height`: blue overhead,
/// pale at the horizon, a dim brown ground, and the sun where the
/// scene's light comes from — bright enough to be seen in the reflections
/// its harmonics and cube light the yard with.
pub fn sky_hdr(width: u32, height: u32) -> Vec<u8> {
    let sun = sun_direction().map(|c| -c);
    let mut out =
        format!("#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y {height} +X {width}\n").into_bytes();
    for y in 0..height {
        for x in 0..width {
            let u = (x as f32 + 0.5) / width as f32;
            let v = (y as f32 + 0.5) / height as f32;
            // The engine's panorama: longitude from −Z through +X, polar
            // from +Y (`Panorama::direction`).
            let longitude = (u - 0.5) * std::f32::consts::TAU;
            let polar = v * std::f32::consts::PI;
            let d = [
                polar.sin() * longitude.sin(),
                polar.cos(),
                -polar.sin() * longitude.cos(),
            ];
            rgbe(&mut out, sky(d, sun));
        }
    }
    out
}

/// The sky's radiance along unit `d`, with the sun towards unit `sun`.
fn sky(d: [f32; 3], sun: [f32; 3]) -> [f32; 3] {
    let mix = |a: [f32; 3], b: [f32; 3], t: f32| [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t);
    let zenith = [0.05, 0.13, 0.42];
    let horizon = [0.36, 0.38, 0.4];
    let ground = [0.05, 0.045, 0.04];
    let mut c = if d[1] >= 0.0 {
        mix(horizon, zenith, d[1].sqrt())
    } else {
        mix(horizon, ground, (-d[1] * 4.0).min(1.0))
    };
    let along = d[0] * sun[0] + d[1] * sun[1] + d[2] * sun[2];
    let glow = along.max(0.0).powi(64) * 2.0;
    let disc = if along > 0.996 { 60.0 } else { 0.0 };
    for channel in &mut c {
        *channel += glow + disc;
    }
    c
}

/// One texel in RGBE, as `image` and every Radiance reader takes.
fn rgbe(out: &mut Vec<u8>, c: [f32; 3]) {
    let v = c[0].max(c[1]).max(c[2]);
    if v < 1e-32 {
        out.extend([0, 0, 0, 0]);
        return;
    }
    let exponent = v.log2().floor() as i32 + 1;
    let scale = 256.0 / 2f32.powi(exponent);
    out.extend([
        (c[0] * scale) as u8,
        (c[1] * scale) as u8,
        (c[2] * scale) as u8,
        (exponent + 128) as u8,
    ]);
}

/// Mira as 16 × 24 pixel art, top row first: hair, a face with two
/// eyes, a violet robe with a sash, feet. Clear around her, so her sprite
/// is cut out by its alpha.
pub fn mira_png() -> Vec<u8> {
    fanalor_testkit::png_bytes_with(16, 24, |x, y| mira(x as i32, y as i32))
}

fn mira(x: i32, y: i32) -> [u8; 4] {
    const CLEAR: [u8; 4] = [0, 0, 0, 0];
    const HAIR: [u8; 4] = [92, 44, 22, 255];
    const SKIN: [u8; 4] = [236, 196, 160, 255];
    const EYE: [u8; 4] = [30, 24, 40, 255];
    const ROBE: [u8; 4] = [120, 70, 170, 255];
    const SASH: [u8; 4] = [235, 190, 60, 255];
    const SHOE: [u8; 4] = [50, 36, 30, 255];
    // Columns out from the middle two: 0 for 7 and 8.
    let half = |x: i32| if x < 8 { 7 - x } else { x - 8 };
    match y {
        // Hair, rounded at the top.
        0 if (5..11).contains(&x) => HAIR,
        1..=2 if (4..12).contains(&x) => HAIR,
        // The face, framed by hair.
        3..=7 if x == 4 || x == 11 => HAIR,
        5 if x == 6 || x == 9 => EYE,
        3..=7 if (5..11).contains(&x) => SKIN,
        8 if (6..10).contains(&x) => SKIN,
        // The robe, widening to the hem, with arms at its sides.
        9..=21 => {
            let width = 3 + (y - 9) / 3;
            if half(x) <= width {
                if y == 14 {
                    SASH
                } else {
                    ROBE
                }
            } else if (10..=15).contains(&y) && half(x) == width + 1 {
                SKIN
            } else {
                CLEAR
            }
        }
        22..=23 if (5..7).contains(&x) || (9..11).contains(&x) => SHOE,
        _ => CLEAR,
    }
}

/// A boot's print as 32 × 64, its toe at the top: a sole and a heel, white
/// for the game to colour, softly edged and worn through in places.
pub fn footprint_png() -> Vec<u8> {
    fanalor_testkit::png_bytes_with(32, 64, |x, y| {
        // How far inside an oval about `c`, `r` across and along: 1 at its
        // middle, 0 at its edge.
        let inside = |c: [f32; 2], r: [f32; 2]| {
            let (dx, dy) = (
                (x as f32 + 0.5 - c[0]) / r[0],
                (y as f32 + 0.5 - c[1]) / r[1],
            );
            1.0 - (dx * dx + dy * dy).sqrt()
        };
        let sole = inside([16.0, 22.0], [11.5, 19.0]);
        let heel = inside([16.0, 52.0], [9.0, 9.0]);
        let whole = (sole.max(heel) * 6.0).clamp(0.0, 1.0);
        let worn = 176 + smooth(x, y, 4, 64, 91) * 79 / 255;
        [255, 255, 255, (whole * worn as f32).round() as u8]
    })
}
