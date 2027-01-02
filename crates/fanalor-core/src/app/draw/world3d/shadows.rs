//! What casts a 3D shot's shadows, as the renderer draws it: the draw
//! list's casters with their meshes and materials on the GPU.

use std::ops::Range;

use fanalor_assets::Meshes;
use fanalor_render::render3d::{MeshDraw3D, MAX_CASCADES};
use fanalor_scene::draw3d::Draw3D;
use fanalor_scene::DrawList3D;

use super::surfaces::Surfaces;

/// The sun's caster draws of `list` — its meshes from `meshes`, its
/// materials from `surfaces` — and which of them each cascade draws.
pub(super) fn caster_draws<'a>(
    list: &DrawList3D,
    meshes: &'a Meshes,
    surfaces: &'a Surfaces,
) -> (Vec<MeshDraw3D<'a>>, [Range<u32>; MAX_CASCADES]) {
    let mut cascades = list.cascade_draws.clone();
    let draws = on_the_gpu(&list.caster_draws, &mut cascades, meshes, surfaces);
    (draws, cascades)
}

/// The lamps' caster draws of `list`, and which of them each tile draws:
/// as [`caster_draws`].
pub(super) fn lamp_draws<'a>(
    list: &DrawList3D,
    meshes: &'a Meshes,
    surfaces: &'a Surfaces,
) -> (Vec<MeshDraw3D<'a>>, Vec<Range<u32>>) {
    let mut tiles = list.lamp_tile_draws.clone();
    let draws = on_the_gpu(&list.lamp_draws, &mut tiles, meshes, surfaces);
    (draws, tiles)
}

/// Each of `ranges`' draws among `draws`, one range's after another's. A
/// draw whose mesh is not on the GPU yet is left out, as the view's are, and
/// `ranges` counted anew over what is kept.
fn on_the_gpu<'a>(
    draws: &[Draw3D],
    ranges: &mut [Range<u32>],
    meshes: &'a Meshes,
    surfaces: &'a Surfaces,
) -> Vec<MeshDraw3D<'a>> {
    let mut kept = Vec::with_capacity(draws.len());
    for range in ranges {
        let first = kept.len() as u32;
        let named = draws
            .get(range.start as usize..range.end as usize)
            .unwrap_or(&[]);
        kept.extend(named.iter().filter_map(|draw| {
            Some(MeshDraw3D {
                mesh: meshes.gpu(draw.mesh)?,
                material: surfaces.get(draw.material)?,
                instances: draw.instances.clone(),
                winding: draw.winding,
                skin: draw.skin,
            })
        }));
        *range = first..kept.len() as u32;
    }
    kept
}
