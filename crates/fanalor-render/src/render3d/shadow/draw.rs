//! Casters drawn into a depth from a light: what the cascades' passes and
//! the lamps' tiles share.

use std::ops::Range;

use crate::render3d::instance::Instance3D;
use crate::render3d::lighting::FrameUniform3D;
use crate::render3d::scene::MeshDraw3D;
use crate::render3d::skin::{bind_skin, vertex_of, JointPalettes3D};
use crate::render3d::surface::{AlphaClass, SurfaceBank, SurfaceKey, SurfaceLayouts, SurfacePass};

/// A frame uniform a light's view is drawn through, and the shadow pass's
/// group 0 binding it.
#[derive(Debug)]
pub(super) struct LightFrame {
    buffer: wgpu::Buffer,
    group: wgpu::BindGroup,
}

impl LightFrame {
    pub fn new(device: &wgpu::Device, layouts: &SurfaceLayouts) -> Self {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("shadow-frame-3d"),
            size: size_of::<FrameUniform3D>() as wgpu::BufferAddress,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shadow-frame-3d"),
            layout: &layouts.shadow_frame,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        });
        Self { buffer, group }
    }

    pub fn write(&self, queue: &wgpu::Queue, frame: &FrameUniform3D) {
        queue.write_buffer(&self.buffer, 0, bytemuck::bytes_of(frame));
    }

    /// Binds it as group 0 of `pass`.
    pub fn bind(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_bind_group(0, &self.group, &[]);
    }
}

/// Draws each of `draws` with the instances beside it, a range of
/// `instances` — `total` in the buffer — through `bank`'s shadow
/// pipelines, prepared for them, a skinned one posed by its palette among
/// `palettes`. Group 0 is the caller's.
pub(super) fn draw_casters<'d>(
    pass: &mut wgpu::RenderPass<'_>,
    bank: &SurfaceBank,
    (instances, total): (&wgpu::Buffer, u32),
    palettes: &JointPalettes3D,
    draws: impl Iterator<Item = (&'d MeshDraw3D<'d>, Range<u32>)>,
) {
    let stride = size_of::<Instance3D>() as wgpu::BufferAddress;
    let mut bound = None;
    for (draw, run) in draws {
        let Some(key) = key(draw) else {
            continue;
        };
        if run.start >= run.end {
            continue;
        }
        if run.end > total {
            log::error!(
                "a caster draw names instances {run:?} of {total}; skipped (a draw list bug)"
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

/// The shadow pipeline `draw` casts through; `None` for a blended surface,
/// which casts nothing (the scene side leaves it out; said if it does not).
pub(super) fn key(draw: &MeshDraw3D<'_>) -> Option<SurfaceKey> {
    let alpha = draw.material.alpha();
    if alpha == AlphaClass::Blend {
        log::error!("a blended surface among the shadow casters; skipped (a draw list bug)");
        return None;
    }
    Some(SurfaceKey {
        shader: draw.material.shader().revision(),
        vertex: vertex_of(draw),
        alpha,
        double_sided: draw.material.double_sided(),
        winding: draw.winding,
        pass: SurfacePass::Shadow,
    })
}
