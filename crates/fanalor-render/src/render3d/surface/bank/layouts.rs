//! A bank's pipeline layouts: one per vertex layout, the skinned one with
//! the joint palette as group 2.

use super::super::key::SurfaceVertex;
use super::super::layouts::SurfaceLayouts;

/// Where `vertex`'s layout is in a bank's pair.
pub(super) fn slot(vertex: SurfaceVertex) -> usize {
    match vertex {
        SurfaceVertex::Plain => 0,
        SurfaceVertex::Skinned => 1,
    }
}

/// The pipeline layouts of a bank whose group 0 is `frame`: the frame and
/// a material for a plain mesh, and the skin's palette after them for a
/// skinned one — in [`slot`] order.
pub(super) fn pipeline_layouts(
    device: &wgpu::Device,
    label: &str,
    frame: &wgpu::BindGroupLayout,
    layouts: &SurfaceLayouts,
) -> [wgpu::PipelineLayout; 2] {
    let plain = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(&format!("{label}-layout")),
        bind_group_layouts: &[Some(frame), Some(&layouts.material)],
        immediate_size: 0,
    });
    let skinned = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(&format!("{label}-skinned-layout")),
        bind_group_layouts: &[Some(frame), Some(&layouts.material), Some(&layouts.skin)],
        immediate_size: 0,
    });
    [plain, skinned]
}
