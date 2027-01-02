//! Mesh draws that leave their depth and no colour: into a light's shadow,
//! and before the 3D pass for its ambient occlusion.

use std::ops::Range;

use super::instance::Instance3D;
use super::scene::MeshDraw3D;
use super::skin::{bind_skin, vertex_of, JointPalettes3D};
use super::surface::{AlphaClass, SurfaceBank, SurfaceKey, SurfacePass};

/// Draws each of `draws` with the instances beside it, a range of
/// `instances` — `total` in the buffer — through `bank`'s pipelines,
/// prepared for them, a skinned one posed by its palette among `palettes`.
/// Group 0 is the caller's.
pub(super) fn draw_depth<'d>(
    pass: &mut wgpu::RenderPass<'_>,
    bank: &SurfaceBank,
    (instances, total): (&wgpu::Buffer, u32),
    palettes: &JointPalettes3D,
    draws: impl Iterator<Item = (&'d MeshDraw3D<'d>, Range<u32>)>,
) {
    let stride = size_of::<Instance3D>() as wgpu::BufferAddress;
    let mut bound = None;
    for (draw, run) in draws {
        let Some(key) = depth_key(draw, bank.pass()) else {
            continue;
        };
        if run.start >= run.end {
            continue;
        }
        if run.end > total {
            log::error!(
                "a depth draw names instances {run:?} of {total}; skipped (a draw list bug)"
            );
            continue;
        }
        if bound != Some(key) {
            let Some(pipeline) = bank.pipeline(key) else {
                continue;
            };
            pass.set_pipeline(pipeline);
            bound = Some(key);
        }
        pass.set_bind_group(1, draw.material.bind_group(), &[]);
        if !bind_skin(pass, draw, palettes, false) {
            continue;
        }
        pass.set_vertex_buffer(0, draw.mesh.vertices().slice(..));
        pass.set_vertex_buffer(
            1,
            instances.slice(u64::from(run.start) * stride..u64::from(run.end) * stride),
        );
        pass.set_index_buffer(draw.mesh.indices().slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..draw.mesh.index_count(), 0, 0..run.end - run.start);
    }
}

/// The pipeline `draw` leaves its depth through in `pass`, one that draws
/// depth alone; `None` for a blended surface, which leaves none (the caller
/// leaves it out; said if it does not).
pub(super) fn depth_key(draw: &MeshDraw3D<'_>, pass: SurfacePass) -> Option<SurfaceKey> {
    let alpha = draw.material.alpha();
    if alpha == AlphaClass::Blend {
        log::error!("a blended surface in the {pass:?} pass; skipped (a draw list bug)");
        return None;
    }
    Some(SurfaceKey {
        shader: draw.material.shader().revision(),
        vertex: vertex_of(draw),
        alpha,
        double_sided: draw.material.double_sided(),
        winding: draw.winding,
        pass,
    })
}
