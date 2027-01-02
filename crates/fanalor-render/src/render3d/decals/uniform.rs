//! The decals' uniform block, as the lit shader reads it
//! (`decals3d.wgsl`).

use bytemuck::{Pod, Zeroable};
use glam::Vec3;

use super::atlas::Cell;
use super::{DecalInstance3D, DecalShows3D, MAX_DECALS, MAX_DECAL_SETS};

/// One decal: 112 bytes.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub(super) struct DecalGpu {
    to_box: [[f32; 4]; 3],
    color: [f32; 4],
    look: [f32; 4],
    size: [f32; 4],
    cell: [f32; 4],
}

/// The vectors of sets, two sets each: the empty one and the rest.
const SET_VECTORS: usize = (MAX_DECAL_SETS + 1).div_ceil(2);

/// Where the sets start in the block.
pub(super) const SETS_AT: u64 = (MAX_DECALS * size_of::<DecalGpu>()) as u64;

/// The block's size: within the 16 KiB WebGL2 guarantees.
pub(super) const BLOCK_BYTES: u64 = SETS_AT + 16 * SET_VECTORS as u64;

const _: () = assert!(BLOCK_BYTES <= 16 * 1024);

impl DecalGpu {
    /// `decal` as the block holds it, its picture in `cell` of an atlas
    /// `side` texels across; `None` when it has a picture and no cell.
    pub fn new(decal: &DecalInstance3D, cell: Option<Cell>, side: u32) -> Option<Self> {
        let (kind, width) = match decal.shows {
            DecalShows3D::Picture(_) => (0.0, 0.0),
            DecalShows3D::Disc => (1.0, 0.0),
            DecalShows3D::Ring { width } => (2.0, width.max(0.0)),
        };
        let cell = match cell {
            Some(cell) => {
                let of = 1.0 / side as f32;
                [
                    cell.x as f32 * of,
                    cell.y as f32 * of,
                    cell.side as f32 * of,
                    cell.side.ilog2() as f32,
                ]
            }
            None if kind == 0.0 => return None,
            None => [0.0; 4],
        };
        let [r, g, b] = decal.color.map(|c| finite(c).max(0.0));
        let [x, y, z, _] = decal.to_box[1];
        Some(Self {
            to_box: decal.to_box,
            color: [r, g, b, finite(decal.opacity).clamp(0.0, 1.0)],
            look: [
                finite(decal.emission).max(0.0),
                finite(decal.normal_fade).clamp(0.0, 1.0),
                Vec3::new(x, y, z).length_recip(),
                kind,
            ],
            size: [decal.size[0], decal.size[1], finite(width), 0.0],
            cell,
        })
    }
}

/// `masks`, the set 1 first, as the block's vectors of two sets from the
/// empty set on.
pub(super) fn sets(masks: &[u64]) -> Vec<[u32; 4]> {
    let words = |mask: u64| [mask as u32, (mask >> 32) as u32];
    let all: Vec<u64> = std::iter::once(0)
        .chain(masks.iter().copied().take(MAX_DECAL_SETS))
        .collect();
    all.chunks(2)
        .map(|pair| {
            let [a, b] = words(pair[0]);
            let [c, d] = words(pair.get(1).copied().unwrap_or(0));
            [a, b, c, d]
        })
        .collect()
}

fn finite(value: f32) -> f32 {
    if value.is_finite() {
        value
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use glam::Affine3A;

    use super::*;

    #[test]
    fn the_block_is_what_the_shader_declares() {
        assert_eq!(size_of::<DecalGpu>(), 112);
        assert_eq!(BLOCK_BYTES, 15_360);
        let module =
            wgpu::naga::front::wgsl::parse_str(&crate::render3d::surface::standard_source())
                .expect("parses");
        let (_, block) = module
            .types
            .iter()
            .find(|(_, t)| t.name.as_deref() == Some("Decals3DGpu"))
            .expect("declared");
        let wgpu::naga::TypeInner::Struct { members, span } = &block.inner else {
            panic!("no struct");
        };
        assert_eq!(u64::from(*span), BLOCK_BYTES);
        assert_eq!(u64::from(members[1].offset), SETS_AT);
    }

    #[test]
    fn a_set_s_number_is_its_place_two_to_a_vector() {
        assert_eq!(sets(&[]), [[0; 4]]);
        let packed = sets(&[0b11, 1 << 32 | 1]);
        assert_eq!(packed, [[0, 0, 3, 0], [1, 1, 0, 0]]);
        let full = vec![1; MAX_DECAL_SETS + 5];
        assert_eq!(sets(&full).len(), SET_VECTORS);
    }

    #[test]
    fn broken_numbers_reach_no_pixel() {
        let mut decal =
            DecalInstance3D::new(Affine3A::IDENTITY, Vec3::ONE, DecalShows3D::Disc).expect("a box");
        decal.color = [f32::NAN, -1.0, 2.0];
        decal.opacity = f32::INFINITY;
        decal.emission = f32::NAN;
        decal.shows = DecalShows3D::Ring { width: f32::NAN };
        let gpu = DecalGpu::new(&decal, None, 1024).expect("needs no cell");
        assert_eq!(gpu.color, [0.0, 0.0, 2.0, 0.0]);
        assert_eq!(gpu.look[0], 0.0);
        assert_eq!(gpu.size[2], 0.0);
        decal.shows = DecalShows3D::Picture(0);
        assert!(DecalGpu::new(&decal, None, 1024).is_none(), "not drawn yet");
    }
}
