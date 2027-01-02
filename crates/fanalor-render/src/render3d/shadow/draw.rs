//! A light's view that casters are drawn through: what the cascades' passes
//! and the lamps' tiles share, the draws aside
//! ([`depth_draws`](crate::render3d::depth_draws)).

use crate::render3d::lighting::FrameUniform3D;
use crate::render3d::surface::SurfaceLayouts;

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
