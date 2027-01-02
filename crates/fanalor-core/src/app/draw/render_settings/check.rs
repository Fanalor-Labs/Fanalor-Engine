//! The numbers a render file may ask for, its own settings' and a level's:
//! each refused with why.

use fanalor_render::render3d::{LAMP_TILES, MAX_ANISOTROPY};

/// The shadow map sides a project may ask for: powers of two from 256 to
/// 8192. The device may still cut it to its own limit (2048 is all WebGL2
/// guarantees), said once (`Renderer::shadow_resolution`).
const SHADOW_RESOLUTIONS: std::ops::RangeInclusive<u32> = 256..=8192;

/// The sky cube sides a project may ask for: powers of two from 32 to 2048
/// (Godot's `radiance_size` choices). The device may still cut it to its
/// own limit, said once (`Renderer::radiance_size`).
const RADIANCE_SIZES: std::ops::RangeInclusive<u32> = 32..=2048;

pub(super) fn msaa(samples: u32) -> Result<(), String> {
    if matches!(samples, 1 | 4) {
        return Ok(());
    }
    Err(format!(
        "msaa {samples}: 1 (off) or 4 — what every device draws"
    ))
}

pub(super) fn shadow_resolution(side: u32) -> Result<(), String> {
    power_of_two("shadow_resolution", side, &SHADOW_RESOLUTIONS)
}

pub(super) fn radiance_size(side: u32) -> Result<(), String> {
    power_of_two("radiance_size", side, &RADIANCE_SIZES)
}

fn power_of_two(
    name: &str,
    side: u32,
    sides: &std::ops::RangeInclusive<u32>,
) -> Result<(), String> {
    if side.is_power_of_two() && sides.contains(&side) {
        return Ok(());
    }
    Err(format!(
        "{name} {side}: a power of two from {} to {}",
        sides.start(),
        sides.end()
    ))
}

pub(super) fn lamp_shadow_tiles(tiles: u32) -> Result<(), String> {
    if tiles as usize <= LAMP_TILES {
        return Ok(());
    }
    Err(format!(
        "lamp_shadow_tiles {tiles}: 0 (off) to {LAMP_TILES}, all there are"
    ))
}

/// `asked` within what there is, said where that is not it.
pub(super) fn usable_anisotropy(asked: u32) -> u32 {
    let usable = asked.clamp(1, MAX_ANISOTROPY);
    if usable != asked {
        log::warn!("anisotropy {asked}: 1 (none) to {MAX_ANISOTROPY}; taken as {usable}");
    }
    usable
}
