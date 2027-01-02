//! What a tile holds, as a number: every input its pixels are made from,
//! hashed.

use std::hash::{DefaultHasher, Hash, Hasher};

use super::casters::LampCasters3D;
use super::tile::LampTile3D;
use crate::render3d::scene::MeshDraw3D;
use crate::render3d::skin::{vertex_of, JointPalette3D};

/// What `tile`, `side` texels wide, would hold once its casters were
/// drawn; `None` when that cannot be told from one frame to the next, so
/// it must be drawn.
///
/// **From what is drawn, not from what is said to have changed**: the view
/// it is drawn through, and for each caster its mesh as it is on the GPU (a
/// reloaded one is another), its sides and winding, where it stands and its
/// joints' pose; for one cut out or that moves its vertices, its material
/// too, its tint, and the shader `drawn` says it runs. An opaque one that
/// moves none is drawn with no fragment stage: what it looks like casts
/// nothing, so a colour that pulses draws no tile. Two tiles with one key
/// hold the same pixels. `None` for
/// a caster whose shadow depends on more: a cut-out or a moving vertex
/// that reads the time, or a picture a camera draws into
/// ([`SurfaceMaterial3D::shadow_is_live`](crate::render3d::SurfaceMaterial3D::shadow_is_live)).
///
/// The casters' order does not count: a depth test keeps the nearest
/// whatever came first.
pub(super) fn tile_key(
    tile: &LampTile3D,
    side: u32,
    (at, casters, skins): (usize, &LampCasters3D<'_>, &[JointPalette3D]),
    drawn: impl Fn(&MeshDraw3D<'_>) -> Option<u64>,
) -> Option<u64> {
    let mut view = DefaultHasher::new();
    view.write(bytemuck::bytes_of(&tile.view_proj));
    view.write(bytemuck::bytes_of(&tile.position));
    side.hash(&mut view);
    let (mut all, mut count) = (0u64, 0u64);
    for draw in casters.of_tile(at) {
        if draw.material.shadow_is_live() {
            return None;
        }
        let mut kind = DefaultHasher::new();
        let shaped = draw.material.shapes_its_shadow();
        let shader = drawn(draw);
        draw.mesh.id().hash(&mut kind);
        draw.material.double_sided().hash(&mut kind);
        draw.winding.hash(&mut kind);
        // Whether it is drawn at all: not while none of its pipelines is
        // ready, and then it casts once one is.
        (shaped, shader.is_some()).hash(&mut kind);
        if shaped {
            (draw.material.id(), shader).hash(&mut kind);
        }
        vertex_of(draw).hash(&mut kind);
        if let Some(palette) = draw.skin.and_then(|skin| skins.get(skin as usize)) {
            kind.write(palette.bytes());
        }
        for instance in casters.instances_of(draw) {
            let mut one = kind.clone();
            // Not its lights: which ones it is lit by casts nothing.
            one.write(bytemuck::bytes_of(&instance.model));
            if shaped {
                one.write(bytemuck::bytes_of(&instance.tint));
            }
            all = all.wrapping_add(one.finish());
            count += 1;
        }
    }
    (all, count).hash(&mut view);
    Some(view.finish())
}
