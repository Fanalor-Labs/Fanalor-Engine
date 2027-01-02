//! Clears one tile of the lamps' layer: a pass clears its whole
//! attachment or none of it, so a tile's own cells are cleared by drawing
//! the far face over them.

use crate::render3d::shadow::map::SHADOW_FORMAT;

/// Draws a triangle over the viewport at the far face, whatever the depth
/// there.
#[derive(Debug)]
pub(super) struct ClearTile {
    pipeline: wgpu::RenderPipeline,
}

impl ClearTile {
    pub fn new(device: &wgpu::Device) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("lamp-tile-clear-3d"),
            source: wgpu::ShaderSource::Wgsl(crate::shader::SHADOW_CLEAR_3D.into()),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("lamp-tile-clear-3d"),
            bind_group_layouts: &[],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("lamp-tile-clear-3d"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_clear"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: None,
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: SHADOW_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        Self { pipeline }
    }

    /// Clears `pass`'s viewport. Leaves its pipeline bound.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_pipeline(&self.pipeline);
        pass.draw(0..3, 0..1);
    }
}
