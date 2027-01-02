//! A bank's pipeline layouts: one per vertex layout, the skinned one with
//! the joint palette as group 2, and the same two again for the materials
//! with layers in the same slots.

use std::collections::HashMap;

use super::super::key::SurfaceVertex;
use super::super::layouts::SurfaceLayouts;
use super::super::slots::OwnSlots;

/// The pipeline layouts of one bank, by vertex layout and by which slots of
/// group 1 hold layers.
#[derive(Debug)]
pub(super) struct PipelineLayouts {
    label: &'static str,
    /// Group 0: the main pass's frame, or the shadow and ID passes'.
    frame: wgpu::BindGroupLayout,
    surfaces: SurfaceLayouts,
    /// In [`at`] order.
    pictures: [wgpu::PipelineLayout; 2],
    /// Those with layers, each pair made with the first material that needs
    /// it: as many as the ways of it a game draws, and none for one that
    /// draws none.
    layered: HashMap<OwnSlots, [wgpu::PipelineLayout; 2]>,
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
            pictures: pair(device, label, frame, layouts, OwnSlots::PICTURES),
            layered: HashMap::new(),
        }
    }

    /// The layout of a pipeline drawing `vertex` with `slots`, made if it
    /// is the first with layers in those.
    pub fn get(
        &mut self,
        device: &wgpu::Device,
        vertex: SurfaceVertex,
        slots: OwnSlots,
    ) -> &wgpu::PipelineLayout {
        let pair = if slots == OwnSlots::PICTURES {
            &self.pictures
        } else {
            self.layered
                .entry(slots)
                .or_insert_with(|| pair(device, self.label, &self.frame, &self.surfaces, slots))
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
    let plain = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(&format!("{label}-layout")),
        bind_group_layouts: &[Some(frame), Some(&material)],
        immediate_size: 0,
    });
    let skinned = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(&format!("{label}-skinned-layout")),
        bind_group_layouts: &[Some(frame), Some(&material), Some(&layouts.skin)],
        immediate_size: 0,
    });
    [plain, skinned]
}
