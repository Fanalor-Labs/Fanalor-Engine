//! The pictures of the ground a new 3D game starts with
//! (`assets/materials/ground.material.ron`), made here: four tiles and where
//! each is. `cargo test -p fanalor-assets --test ground -- --ignored` writes them
//! into `assets/` again, and the ground's shader into the courtyard's assets,
//! whose ground has pictures of its own; the other tests hold what is shipped to
//! what the code makes.

use std::path::{Path, PathBuf};

use fanalor_testkit::png_bytes_with;

/// A tile's side and the weights' one, in texels.
const TILE: u32 = 64;
const WEIGHTS: u32 = 128;

/// What the courtyard has a copy of, by its path under an asset root.
const SHADER: &str = "materials/ground.wgsl";

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn engine() -> PathBuf {
    workspace().join("assets")
}

fn courtyard() -> PathBuf {
    workspace().join("games/courtyard/assets")
}

/// A number of 0 to 255 that looks like chance and is the same every time.
fn chance(x: u32, y: u32, seed: u32) -> i32 {
    let mut h = x
        .wrapping_mul(0x9E37_79B1)
        .wrapping_add(y.wrapping_mul(0x85EB_CA77))
        .wrapping_add(seed.wrapping_mul(0xC2B2_AE3D));
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    ((h ^ (h >> 15)) & 255) as i32
}

/// Smooth chance, 0 to 255, over cells of `cell` texels, and the same again
/// every `side`: in whole numbers, so that every machine makes one picture.
fn smooth(x: u32, y: u32, cell: u32, side: u32, seed: u32) -> i32 {
    let cells = side / cell;
    let (cx, cy) = (x / cell, y / cell);
    let ease = |t: u32| {
        // 3t² − 2t³, in 256ths.
        let t = (t * 256 / cell) as i32;
        t * t * (768 - 2 * t) / 65536
    };
    let (tx, ty) = (ease(x % cell), ease(y % cell));
    let at = |dx: u32, dy: u32| chance((cx + dx) % cells, (cy + dy) % cells, seed);
    let mix = |a: i32, b: i32, t: i32| (a * (256 - t) + b * t) / 256;
    mix(mix(at(0, 0), at(1, 0), tx), mix(at(0, 1), at(1, 1), tx), ty)
}

/// A tile between two colours, by `shade`, 0 to 255, in sixteen steps.
fn tile(dark: [i32; 3], light: [i32; 3], shade: impl Fn(u32, u32) -> i32) -> Vec<u8> {
    png_bytes_with(TILE, TILE, |x, y| {
        let step = (shade(x, y).clamp(0, 255) * 15 + 127) / 255;
        let c = |i: usize| (dark[i] + (light[i] - dark[i]) * step / 15) as u8;
        [c(0), c(1), c(2), 255]
    })
}

/// How much of each layer is where: grass, earth along a winding path, rock in
/// one corner, sand in the one across; together always the whole.
fn weights() -> Vec<u8> {
    png_bytes_with(WEIGHTS, WEIGHTS, |x, y| {
        let wave = |cell, seed| smooth(x, y, cell, WEIGHTS, seed) - 128;
        let (x, y) = (x as i32, y as i32);
        // 0 to 255 over `over` texels either side of `edge`.
        let past = |value: i32, edge: i32, over: i32| {
            ((value - edge + over) * 255 / (2 * over)).clamp(0, 255)
        };
        let path = 255 - past((x - 64 - wave(32, 1) / 6).abs(), 9, 4);
        let corner = |cx: i32, cy: i32, seed| {
            let (dx, dy) = (x - cx, y - cy);
            255 - past(dx * dx + dy * dy + wave(16, seed) * 6, 1700, 500)
        };
        let (rock, sand) = (corner(108, 20, 2), corner(20, 108, 3));
        let sand = sand * (255 - rock) / 255;
        let earth = path * (255 - rock - sand) / 255;
        let grass = 255 - rock - sand - earth;
        [grass, earth, rock, sand].map(|w| w as u8)
    })
}

/// The pictures, by their paths.
fn pictures() -> Vec<(&'static str, Vec<u8>)> {
    let of = |x, y, cell, seed| smooth(x, y, cell, TILE, seed);
    vec![
        (
            "textures/ground/grass.png",
            tile([38, 66, 24], [104, 138, 58], |x, y| {
                (of(x, y, 16, 11) + of(x, y, 4, 12) + 2 * chance(x, y / 2, 13)) / 4
            }),
        ),
        (
            "textures/ground/earth.png",
            tile([72, 50, 34], [136, 104, 74], |x, y| {
                (2 * of(x, y, 16, 21) + of(x, y, 8, 22) + chance(x, y, 23)) / 4
            }),
        ),
        (
            "textures/ground/rock.png",
            tile([70, 72, 78], [152, 152, 150], |x, y| {
                // Dark along the lines where the noise is half way.
                let crack = (of(x, y, 16, 31) - 128).abs() * 6;
                crack.min(190) * 3 / 4 + of(x, y, 4, 32) / 4 + 40
            }),
        ),
        (
            "textures/ground/sand.png",
            tile([176, 150, 104], [222, 200, 150], |x, y| {
                (of(x, y, 32, 41) + of(x, y, 8, 42) + 2 * chance(x, y, 43)) / 4
            }),
        ),
        ("textures/ground/weights.png", weights()),
    ]
}

#[test]
#[ignore = "writes the ground's pictures and the courtyard's shader"]
fn write_the_ground() {
    std::fs::create_dir_all(engine().join("textures/ground")).expect("a folder");
    for (path, bytes) in pictures() {
        std::fs::write(engine().join(path), bytes).expect("written");
    }
    std::fs::copy(engine().join(SHADER), courtyard().join(SHADER)).expect("copied");
}

#[test]
fn the_ground_shipped_is_the_one_made_here_and_the_courtyard_s_shader_its_own() {
    const AGAIN: &str = "run `cargo test -p fanalor-assets --test ground -- --ignored`";
    for (path, bytes) in pictures() {
        let shipped = std::fs::read(engine().join(path));
        assert!(
            shipped.is_ok_and(|shipped| shipped == bytes),
            "{path}: {AGAIN}"
        );
    }
    let of = |root: PathBuf| std::fs::read(root.join(SHADER)).ok();
    assert!(of(engine()).is_some(), "{SHADER}");
    assert_eq!(
        of(engine()),
        of(courtyard()),
        "the courtyard's {SHADER}: {AGAIN}"
    );
}

#[test]
fn the_weights_are_the_whole_everywhere_and_each_layer_is_somewhere_alone() {
    let picture = image::load_from_memory(&weights()).expect("a picture");
    let picture = picture.to_rgba8();
    let mut alone = [0; 4];
    for pixel in picture.pixels() {
        let sum: u32 = pixel.0.iter().map(|&w| u32::from(w)).sum();
        assert_eq!(sum, 255, "{pixel:?}");
        if let Some(layer) = pixel.0.iter().position(|&w| w == 255) {
            alone[layer] += 1;
        }
    }
    assert!(alone.iter().all(|&texels| texels > 300), "{alone:?}");
}
