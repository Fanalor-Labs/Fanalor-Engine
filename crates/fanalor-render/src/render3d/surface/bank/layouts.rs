//! A bank's pipeline layouts: one per vertex layout, the skinned one with
//! the joint palette as group 2, and the same two again for the materials
//! with more than four textures of their own.

use super::super::key::SurfaceVertex;
use super::super::layouts::SurfaceLayouts;
use super::super::slots::OwnSlots;

/// The pipeline layouts of one bank, by vertex layout and by how many
/// slots group 1 has.
#[derive(Debug)]
pub(super) struct PipelineLayouts {
    label: &'static str,
    /// Group 0: the main pass's frame, or the shadow and ID passes'.
    frame: wgpu::BindGroupLayout,
    surfaces: SurfaceLayouts,
    /// In [`at`] order.
    four: [wgpu::PipelineLayout; 2],
    /// Made with the first material that needs them: a game with none
    /// makes no more layouts than it did.
    eight: Option<[wgpu::PipelineLayout; 2]>,
}

/// Where `vertex`'s layout is in a pair.
fn at(vertex: SurfaceVertex) -> usize {
    match vertex {
        SurfaceVertex::Plain => 0,
        SurfaceVertex::Skinned => 1,
    }
}

impl PipelineLayouts {
    /// Those of a bank whose group 0 is `frame`.
    pub fn new(
        device: &wgpu::Device,
        label: &'static str,
        frame: &wgpu::BindGroupLayout,
        layouts: &SurfaceLayouts,
    ) -> Self {
        Self {
            label,
            frame: frame.clone(),
            surfaces: layouts.clone(),
            four: pair(device, label, frame, layouts, OwnSlots::Four),
            eight: None,
        }
    }

    /// The layout of a pipeline drawing `vertex` with `slots`, made if it
    /// is the first with eight.
    pub fn get(
        &mut self,
        device: &wgpu::Device,
        vertex: SurfaceVertex,
        slots: OwnSlots,
    ) -> &wgpu::PipelineLayout {
        let pair = match slots {
            OwnSlots::Four => &self.four,
            OwnSlots::Eight => self.eight.get_or_insert_with(|| {
                pair(device, self.label, &self.frame, &self.surfaces, slots)
            }),
        };
        &pair[at(vertex)]
    }
}

/// The frame and a material for a plain mesh, and the skin's palette after
/// them for a skinned one — in [`at`] order.
fn pair(
    device: &wgpu::Device,
    label: &str,
    frame: &wgpu::BindGroupLayout,
    layouts: &SurfaceLayouts,
    slots: OwnSlots,
) -> [wgpu::PipelineLayout; 2] {
    let material = slots.layout(device, layouts);
    let textures = slots.count();
    let plain = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(&format!("{label}-{textures}-layout")),
        bind_group_layouts: &[Some(frame), Some(&material)],
        immediate_size: 0,
    });
    let skinned = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(&format!("{label}-{textures}-skinned-layout")),
        bind_group_layouts: &[Some(frame), Some(&material), Some(&layouts.skin)],
        immediate_size: 0,
    });
    [plain, skinned]
}
