//! The ground's pictures: three tiles — flagstones, moss and trodden
//! earth — the flagstones' normal map, and the weights that say how much
//! of each is where, painted once over the yard and the garden.
//! `materials/ground.material.ron` puts them together.
//!
//! In whole numbers but for the normals, whose sums and square roots round
//! alike everywhere, so every machine writes the same bytes.

use fanalor_testkit::png_bytes_with;

use crate::layout::*;
use crate::noise::{chance, smooth};

/// A tile's side and the weights', in texels.
const TILE: u32 = 128;
const WEIGHTS: u32 = 128;
/// How many texels of a stone's edge are the joint's, and the slope down
/// into it, 2 cm each where a tile covers 2.5 m.
const JOINT: i32 = 1;
const BEVEL: i32 = 2;

/// The pictures, by their paths.
pub fn files() -> Vec<(String, Vec<u8>)> {
    [
        ("paving", paving()),
        ("paving_normal", paving_normal()),
        ("moss", moss()),
        ("earth", earth()),
        ("weights", weights()),
    ]
    .map(|(name, bytes)| (format!("textures/ground/{name}.png"), bytes))
    .into()
}

/// The flagstone at a texel: its number, and how far in from its edge.
fn flagstone(x: u32, y: u32) -> (u32, i32) {
    // Four courses, each with the joints between its stones at its own
    // places, the last stone running on over the tile's edge.
    const COURSE: u32 = TILE / 4;
    const JOINTS: [[u32; 3]; 4] = [[8, 52, 90], [30, 70, 112], [14, 48, 96], [34, 82, 120]];
    let course = y / COURSE;
    let joints = JOINTS[course as usize];
    let stone = joints.iter().filter(|&&joint| x >= joint).count() as u32 % 3;
    let along = joints
        .iter()
        .map(|&joint| {
            // To the joint either way, round the tile's edge.
            let apart = x.abs_diff(joint);
            apart.min(TILE - apart) as i32
        })
        .min()
        .unwrap_or(0);
    let down = (y % COURSE).min(COURSE - 1 - y % COURSE) as i32;
    (course * 3 + stone, along.min(down))
}

/// How high a texel of the paving stands, 0 in a joint to 255: each stone
/// a little over or under the next, its face uneven.
fn height(x: u32, y: u32) -> i32 {
    let (stone, inward) = flagstone(x, y);
    let face = 170
        + chance(stone, 7, 51) / 5
        + smooth(x, y, 16, TILE, 52) / 10
        + smooth(x, y, 4, TILE, 53) / 24;
    let up = ((inward + 1 - JOINT) * 256 / (BEVEL + 1)).clamp(0, 256);
    face * up / 256
}

fn paving() -> Vec<u8> {
    png_bytes_with(TILE, TILE, |x, y| {
        let (stone, inward) = flagstone(x, y);
        if inward < JOINT {
            return [58, 52, 42, 255];
        }
        // Each stone its own shade, and speckled.
        let shade = chance(stone, 3, 54) / 4
            + smooth(x, y, 32, TILE, 55) / 4
            + smooth(x, y, 8, TILE, 56) / 4
            + chance(x / 2, y / 2, 57) / 4;
        between([116, 108, 94], [172, 163, 146], shade)
    })
}

fn paving_normal() -> Vec<u8> {
    png_bytes_with(TILE, TILE, |x, y| {
        let at = |dx: u32, dy: u32| height((x + dx) % TILE, (y + dy) % TILE) as f32;
        // Up the picture is the other way from y down it, as glTF's normal
        // maps have it.
        let slope = [
            (at(TILE - 1, 0) - at(1, 0)) / 255.0,
            (at(0, 1) - at(0, TILE - 1)) / 255.0,
            1.6,
        ];
        let long = (slope[0] * slope[0] + slope[1] * slope[1] + slope[2] * slope[2]).sqrt();
        let byte = |v: f32| ((v / long * 0.5 + 0.5) * 255.0).round() as u8;
        [byte(slope[0]), byte(slope[1]), byte(slope[2]), 255]
    })
}

fn moss() -> Vec<u8> {
    png_bytes_with(TILE, TILE, |x, y| {
        let shade =
            (smooth(x, y, 32, TILE, 61) + smooth(x, y, 8, TILE, 62) + 2 * chance(x, y / 2, 63)) / 4;
        between([50, 76, 30], [116, 150, 72], shade)
    })
}

fn earth() -> Vec<u8> {
    png_bytes_with(TILE, TILE, |x, y| {
        let shade =
            (2 * smooth(x, y, 32, TILE, 71) + smooth(x, y, 8, TILE, 72) + chance(x / 2, y / 2, 73))
                / 4;
        between([84, 62, 44], [142, 112, 82], shade)
    })
}

/// A colour between `dark` and `light` by `shade`, 0 to 255, in sixteen
/// steps: a picture of few colours packs small.
fn between(dark: [i32; 3], light: [i32; 3], shade: i32) -> [u8; 4] {
    let step = (shade.clamp(0, 255) * 15 + 127) / 255;
    let c = |i: usize| (dark[i] + (light[i] - dark[i]) * step / 15) as u8;
    [c(0), c(1), c(2), 255]
}

/// The way worn into the yard and the garden: from where the players start,
/// round the first crate, to the doorway, and on to the tower's foot.
const WAY: [[f32; 2]; 5] = [
    [0.0, 8.0],
    [1.8, 3.0],
    [6.0, -10.0],
    [6.0, -14.0],
    [-2.6, -15.7],
];

/// How much of each layer is where: red the flagstones, green the moss —
/// the garden's grass — and blue the earth; together always the whole.
/// Three layers, so the picture is opaque.
fn weights() -> Vec<u8> {
    png_bytes_with(WEIGHTS, WEIGHTS, |px, py| {
        let metres = GROUND_SIDE / WEIGHTS as f32;
        let x = GROUND_CORNER[0] + (px as f32 + 0.5) * metres;
        let z = GROUND_CORNER[1] + (py as f32 + 0.5) * metres;
        // Uneven edges, half a metre in or out.
        let wave = |seed| (smooth(px, py, 8, WEIGHTS, seed) - 128) as f32 / 256.0;
        let worn = near(to_way(x, z) + wave(81) * 1.4, 0.5, 1.5);
        if z < NORTH_WALL {
            let earth = whole(worn);
            return [0, 255 - earth, earth, 255];
        }
        // Moss where nobody walks: at the walls' feet, round the basin, and
        // in patches.
        let wall = (YARD[0] - x.abs()).min(YARD[1] - z).min(z - NORTH_WALL);
        let [fx, fz] = FOUNTAIN;
        let basin = ((x - fx) * (x - fx) + (z - fz) * (z - fz)).sqrt() - BASIN[1];
        let damp = near(wall.min(basin) + wave(82) * 2.0, 0.1, 1.3);
        let bare = 1.0 - smooth(px, py, 16, WEIGHTS, 83) as f32 / 255.0;
        let patch = near(bare + wave(84) * 0.5, 0.1, 0.3);
        let moss = damp.max(patch * 0.8) * (1.0 - worn);
        let (moss, earth) = (whole(moss), whole(worn * 0.75));
        [255 - moss - earth, moss, earth, 255]
    })
}

/// 1 within `inner` of something, 0 past `outer`, straight between.
fn near(distance: f32, inner: f32, outer: f32) -> f32 {
    ((outer - distance) / (outer - inner)).clamp(0.0, 1.0)
}

/// A share as a byte, in sixteen steps.
fn whole(share: f32) -> u8 {
    (share * 15.0).round() as u8 * 17
}

/// How far `x`, `z` is from the worn way.
fn to_way(x: f32, z: f32) -> f32 {
    WAY.windows(2)
        .map(|leg| {
            let ([ax, az], [bx, bz]) = (leg[0], leg[1]);
            let (dx, dz) = (bx - ax, bz - az);
            let t = ((x - ax) * dx + (z - az) * dz) / (dx * dx + dz * dz);
            let t = t.clamp(0.0, 1.0);
            let (ox, oz) = (x - ax - t * dx, z - az - t * dz);
            (ox * ox + oz * oz).sqrt()
        })
        .fold(f32::MAX, f32::min)
}

#[test]
fn the_weights_are_the_whole_everywhere_and_each_layer_is_somewhere_alone() {
    let picture = image::load_from_memory(&weights()).expect("a picture");
    let mut alone = [0; 3];
    for pixel in picture.to_rgba8().pixels() {
        let [stone, moss, earth, alpha] = pixel.0;
        assert_eq!(u32::from(stone) + u32::from(moss) + u32::from(earth), 255);
        assert_eq!(alpha, 255, "three layers: opaque");
        for (count, share) in alone.iter_mut().zip([stone, moss, earth]) {
            *count += u32::from(share == 255);
        }
    }
    assert!(alone.iter().all(|&texels| texels > 100), "{alone:?}");
}
