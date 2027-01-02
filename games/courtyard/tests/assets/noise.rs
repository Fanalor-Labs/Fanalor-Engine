//! Numbers that look like chance and are the same every time, in whole
//! numbers, so every machine makes one picture.

/// A number of 0 to 255 for `x`, `y` and `seed`.
pub fn chance(x: u32, y: u32, seed: u32) -> i32 {
    let mut h = x
        .wrapping_mul(0x9E37_79B1)
        .wrapping_add(y.wrapping_mul(0x85EB_CA77))
        .wrapping_add(seed.wrapping_mul(0xC2B2_AE3D));
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    ((h ^ (h >> 15)) & 255) as i32
}

/// Smooth chance, 0 to 255, over cells of `cell` texels, and the same again
/// every `side`.
pub fn smooth(x: u32, y: u32, cell: u32, side: u32, seed: u32) -> i32 {
    let cells = side / cell;
    let (cx, cy) = (x / cell, y / cell);
    // 3t² − 2t³, in 256ths.
    let ease = |t: u32| {
        let t = (t * 256 / cell) as i32;
        t * t * (768 - 2 * t) / 65536
    };
    let (tx, ty) = (ease(x % cell), ease(y % cell));
    let at = |dx: u32, dy: u32| chance((cx + dx) % cells, (cy + dy) % cells, seed);
    let mix = |a: i32, b: i32, t: i32| (a * (256 - t) + b * t) / 256;
    mix(mix(at(0, 0), at(1, 0), tx), mix(at(0, 1), at(1, 1), tx), ty)
}
