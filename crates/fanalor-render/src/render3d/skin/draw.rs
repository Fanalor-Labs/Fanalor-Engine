//! What a skinned draw binds beside a plain one, shared by the main, shadow
//! and ID passes.

use super::palettes::JointPalettes3D;
use super::vertex::SkinVertex3D;
use crate::render3d::scene::MeshDraw3D;
use crate::render3d::surface::SurfaceVertex;

/// The vertex layout `draw` is drawn with: skinned when it names a palette
/// and its mesh has a skin stream. A draw naming a palette for a rigid
/// mesh is drawn rigid (the draw list skins only skinned meshes).
pub(crate) fn vertex_of(draw: &MeshDraw3D<'_>) -> SurfaceVertex {
    if draw.skin.is_some() && draw.mesh.skin().is_some() {
        SurfaceVertex::Skinned
    } else {
        SurfaceVertex::Plain
    }
}

/// Binds what a skinned `draw` reads beside the plain buffers — its mesh's
/// skin stream at [`SkinVertex3D::slot`]`(ids)`, its palette from
/// `palettes` as group 2 — and answers whether it can be drawn: a rigid
/// draw binds nothing and can; a skinned one whose palette this frame has
/// not cannot (a draw list bug, said).
pub(crate) fn bind_skin(
    pass: &mut wgpu::RenderPass<'_>,
    draw: &MeshDraw3D<'_>,
    palettes: &JointPalettes3D,
    ids: bool,
) -> bool {
    if vertex_of(draw) == SurfaceVertex::Plain {
        return true;
    }
    let (Some(stream), Some(index)) = (draw.mesh.skin(), draw.skin) else {
        return true;
    };
    if !palettes.bind(pass, index) {
        log::error!(
            "a skinned draw names palette {index} of {}; skipped (a draw list bug)",
            palettes.len()
        );
        return false;
    }
    pass.set_vertex_buffer(SkinVertex3D::slot(ids), stream.slice(..));
    true
}
