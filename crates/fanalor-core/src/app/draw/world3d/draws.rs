//! What a 3D shot's view draws, as the renderer draws it: the draw list's
//! meshes with their GPU buffers and materials, its emitters with their
//! textures.

use fanalor_assets::{Meshes, Textures};
use fanalor_render::render3d::{MeshDraw3D, ParticleDraw3D};
use fanalor_render::wgpu;
use fanalor_scene::{Draw3D, DrawList3D};

use super::surfaces::Surfaces;

/// The draws of `list`'s view — its meshes from `meshes`, its materials
/// from `surfaces` — and of its emitters' particles, their textures from
/// `textures`, `white` where there is none. A draw whose mesh is not on the
/// GPU yet is left out, and the emitters' places counted over what is kept.
///
/// One per mesh, material and winding, not per instance: made each shot,
/// as it borrows this frame's meshes and materials.
pub(super) fn view_draws<'a>(
    list: &DrawList3D,
    (meshes, surfaces): (&'a Meshes, &'a Surfaces),
    (textures, white): (&'a Textures, &'a wgpu::BindGroup),
) -> (Vec<MeshDraw3D<'a>>, Vec<ParticleDraw3D<'a>>) {
    let mesh = |draw: &Draw3D| {
        Some(MeshDraw3D {
            mesh: meshes.gpu(draw.mesh)?,
            material: surfaces.get(draw.material)?,
            instances: draw.instances.clone(),
            winding: draw.winding,
            skin: draw.skin,
        })
    };
    let mut draws = Vec::with_capacity(list.draws.len());
    let mut particles = Vec::with_capacity(list.particle_draws.len());
    let mut emitters = list.particle_draws.iter().peekable();
    for at in 0..=list.draws.len() {
        while let Some(emitter) = emitters.next_if(|emitter| emitter.before as usize <= at) {
            particles.push(ParticleDraw3D {
                texture: emitter
                    .texture
                    .map_or(white, |texture| textures.bind_group(texture)),
                blend: emitter.blend,
                instances: emitter.instances.clone(),
                before: draws.len() as u32,
            });
        }
        draws.extend(list.draws.get(at).and_then(mesh));
    }
    (draws, particles)
}
