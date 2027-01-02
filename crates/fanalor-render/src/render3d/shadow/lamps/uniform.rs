//! The lamps' shadows in the light uniform: what `lamps3d.wgsl`'s
//! `LampsGpu` reads.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3, Vec4};

use super::tile::{LampShadows3D, LAMP_GRID, LAMP_TILES};
use crate::render3d::lighting::MAX_PUNCTUAL;

/// How many texels inside a tile's border a tap's centre is kept: it
/// blends the texels half a one away at most, so none of another tile's.
const INSET_TEXELS: f32 = 1.0;

/// A light with no tile, in the table.
const NO_TILE: u8 = u8::MAX;

/// One tile as it is read.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
struct LampTileGpu {
    /// From the light to the layer: `xy / w` the texture coordinate,
    /// `z / w` the depth.
    from_light: [[f32; 4]; 4],
    /// The texture coordinates a tap may read, least then most.
    rect: [f32; 4],
    /// The biases toward the light and along the normal, in metres for
    /// each metre from the light along the tile's axis.
    bias: [f32; 4],
}

/// The tiles and which lights have them: 1 696 bytes beside the lights in
/// their block (group 0, binding 1).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct LampsGpu {
    /// x: whether any light has a tile; y: the layer they are on.
    params: [u32; 4],
    /// x: half a texel, in texture coordinates.
    texel: [f32; 4],
    /// Each light's first tile, a byte each in the lights' order, 255 for
    /// none.
    first: [u8; MAX_PUNCTUAL],
    tiles: [LampTileGpu; LAMP_TILES],
}

impl LampsGpu {
    /// No light has a tile: nothing is read.
    pub const NONE: Self = Self {
        params: [0; 4],
        texel: [0.0; 4],
        first: [NO_TILE; MAX_PUNCTUAL],
        tiles: [LampTileGpu {
            from_light: [[0.0; 4]; 4],
            rect: [0.0; 4],
            bias: [0.0; 4],
        }; LAMP_TILES],
    };

    /// The block for `lamps` on layer `layer`, each tile in the cell of the
    /// layer's grid `cells` names, in order: along the rows.
    pub fn new(lamps: &LampShadows3D, cells: &[usize], layer: usize) -> Self {
        let mut out = Self::NONE;
        let texel = 1.0 / lamps.resolution().max(1) as f32;
        let side = 1.0 / LAMP_GRID as f32;
        for ((slot, tile), cell) in out.tiles.iter_mut().zip(lamps.tiles()).zip(cells) {
            let grid = LAMP_GRID as usize;
            let (x, y) = ((cell % grid) as f32 * side, (cell / grid) as f32 * side);
            // Clip space's −1..1, y up, into the cell, y down.
            let into = Mat4::from_cols(
                Vec4::new(0.5 * side, 0.0, 0.0, 0.0),
                Vec4::new(0.0, -0.5 * side, 0.0, 0.0),
                Vec4::new(0.0, 0.0, 1.0, 0.0),
                Vec3::new(x + 0.5 * side, y + 0.5 * side, 0.0).extend(1.0),
            );
            let inset = INSET_TEXELS * texel;
            slot.from_light = (into * tile.from_light).to_cols_array_2d();
            slot.rect = [x + inset, y + inset, x + side - inset, y + side - inset];
        }
        for light in lamps.lights() {
            let Some(first) = out.first.get_mut(light.light) else {
                continue;
            };
            *first = u8::try_from(light.first).unwrap_or(NO_TILE);
            // Every tile of a light is as wide.
            let Some(tile) = lamps.tiles().get(light.first) else {
                continue;
            };
            let settings = light.settings;
            let bias = [settings.bias, settings.normal_bias].map(|b| b * tile.texel);
            for slot in &mut out.tiles[lamps.tiles_of(light)] {
                slot.bias = [bias[0], bias[1], 0.0, 0.0];
            }
        }
        if !lamps.lights().is_empty() {
            out.params = [1, layer as u32, 0, 0];
            out.texel = [0.5 * texel, 0.0, 0.0, 0.0];
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render3d::{LampShadowSettings3D, PunctualLight, SpotCone};

    #[test]
    fn a_light_names_its_first_tile_and_each_tile_reads_its_own_cell() {
        assert_eq!(size_of::<LampsGpu>(), 32 + 128 + 16 * 96);
        let point = PunctualLight {
            position: Vec3::new(100.0, 2.0, -50.0),
            color: [1.0; 3],
            energy: 1.0,
            range: 8.0,
            spot: None,
        };
        let spot = PunctualLight {
            spot: Some(SpotCone {
                direction: Vec3::NEG_Y,
                inner: 0.2,
                outer: 0.5,
            }),
            ..point
        };
        let mut lamps = LampShadows3D::new(2048);
        let settings = LampShadowSettings3D {
            bias: 1.0,
            normal_bias: 3.0,
        };
        assert!(lamps.cast(5, &point, &settings));
        assert!(lamps.cast(2, &spot, &settings));
        // The spot's tile in the last cell, the point's from the second on.
        let gpu = LampsGpu::new(&lamps, &[1, 2, 3, 4, 5, 6, 15], 3);
        assert_eq!(gpu.params, [1, 3, 0, 0]);
        assert_eq!((gpu.first[5], gpu.first[2], gpu.first[0]), (0, 6, 255));
        assert_eq!(gpu.texel[0], 0.5 / 2048.0);
        // A metre down from the spot: the middle of the last cell.
        let at =
            Mat4::from_cols_array_2d(&gpu.tiles[6].from_light) * Vec4::new(0.0, -1.0, 0.0, 1.0);
        let uv = at.truncate() / at.w;
        assert!(
            (uv.x - 0.875).abs() < 1e-5 && (uv.y - 0.875).abs() < 1e-5,
            "{uv}"
        );
        assert!(uv.z > 0.9 && uv.z < 1.0, "standard depth: {uv}");
        let inset = 1.0 / 2048.0;
        assert_eq!(
            gpu.tiles[6].rect,
            [0.75 + inset, 0.75 + inset, 1.0 - inset, 1.0 - inset]
        );
        for (i, tile) in lamps.tiles().iter().enumerate() {
            assert_eq!(
                gpu.tiles[i].bias,
                [tile.texel, 3.0 * tile.texel, 0.0, 0.0],
                "tile {i}"
            );
        }
        assert_eq!(gpu.tiles[7], LampsGpu::NONE.tiles[7], "no tile: untouched");
        assert_eq!(
            LampsGpu::new(&LampShadows3D::new(2048), &[], 1),
            LampsGpu::NONE
        );
    }
}
