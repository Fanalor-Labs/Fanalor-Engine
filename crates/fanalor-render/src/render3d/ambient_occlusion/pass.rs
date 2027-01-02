//! The passes that make a view's ambient occlusion: the depth, the occlusion
//! from it, and its blur across and down.

use super::targets::{OcclusionTargets, OCCLUSION_FORMAT};
use super::{depth_pass, AmbientOcclusion3D};
use crate::render3d::scene::Scene3D;
use crate::render3d::skin::JointPalettes3D;
use crate::render3d::surface::{SurfaceBank, SurfaceLayouts};

/// Makes a view's ambient occlusion: its pipelines, made with the first view
/// that has one.
#[derive(Debug)]
pub(in crate::render3d) struct OcclusionPass {
    bank: SurfaceBank,
    /// The block, the depth and its sampler.
    from_depth: wgpu::BindGroupLayout,
    /// The occlusion read and the block.
    from_occlusion: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    make: wgpu::RenderPipeline,
    blur_across: wgpu::RenderPipeline,
    blur_down: wgpu::RenderPipeline,
}

impl OcclusionPass {
    /// A pass whose depth is drawn against `layouts`.
    pub fn new(device: &wgpu::Device, layouts: &SurfaceLayouts) -> Self {
        let module =
            crate::shader::create_module(device, "occlusion-3d", crate::shader::OCCLUSION_3D);
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let block = entry(
            11,
            wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
        );
        let layout = |label, entries: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries,
            })
        };
        let from_depth = layout(
            "occlusion-from-depth-3d",
            &[
                block,
                entry(12, unfiltered()),
                entry(
                    13,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::NonFiltering),
                ),
            ],
        );
        let from_occlusion = layout("occlusion-blur-3d", &[entry(10, unfiltered()), block]);
        let build = |label, group: &wgpu::BindGroupLayout, fragment| {
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &[Some(group)],
                immediate_size: 0,
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_full"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(fragment),
                    compilation_options: Default::default(),
                    targets: &[Some(OCCLUSION_FORMAT.into())],
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        Self {
            bank: SurfaceBank::depth(device, layouts),
            make: build("occlusion-3d", &from_depth, "fs_occlusion"),
            blur_across: build("occlusion-across-3d", &from_occlusion, "fs_blur_across"),
            blur_down: build("occlusion-down-3d", &from_occlusion, "fs_blur_down"),
            sampler: depth_sampler(device),
            from_depth,
            from_occlusion,
        }
    }

    /// Draws `scene`'s depth into `targets` and, where `look` darkens
    /// anything, the occlusion from it. `block` is written for the view
    /// already; `main` is the main pass's group 0 with no occlusion bound, its
    /// instances and its palettes.
    pub fn record(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        (look, targets): (AmbientOcclusion3D, &OcclusionTargets),
        block: &wgpu::Buffer,
        scene: &Scene3D<'_>,
        main: (&wgpu::BindGroup, Option<&wgpu::Buffer>, &JointPalettes3D),
    ) {
        depth_pass::draw(
            device,
            encoder,
            &mut self.bank,
            targets.depth(),
            scene,
            main,
        );
        if !look.darkens() {
            return;
        }
        let block = wgpu::BindGroupEntry {
            binding: 11,
            resource: block.as_entire_binding(),
        };
        let texture = |binding, view| wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::TextureView(view),
        };
        let group = |layout, entries: &[wgpu::BindGroupEntry<'_>]| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("occlusion-3d"),
                layout,
                entries,
            })
        };
        // Three small groups a view: kept, they would have to be known for
        // this pass's and these targets' both.
        let depth = group(
            &self.from_depth,
            &[
                block.clone(),
                texture(12, targets.depth()),
                wgpu::BindGroupEntry {
                    binding: 13,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        );
        let (finished, between) = (targets.occlusion(), targets.between());
        let across = group(
            &self.from_occlusion,
            &[texture(10, finished), block.clone()],
        );
        let down = group(&self.from_occlusion, &[texture(10, between), block]);
        full(encoder, &self.make, &depth, finished);
        full(encoder, &self.blur_across, &across, between);
        full(encoder, &self.blur_down, &down, finished);
    }
}

/// A texture read where it is, unfiltered: what a depth's is.
pub(in crate::render3d) fn unfiltered() -> wgpu::BindingType {
    wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: false },
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    }
}

/// What a depth is read through. WebGL2 holds one incomplete, and reads 0
/// from it, without a sampler that is nearest throughout
/// (`docs/api-notes/wgpu.md`).
pub(in crate::render3d) fn depth_sampler(device: &wgpu::Device) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("depth-3d"),
        ..Default::default()
    })
}

/// Fills `target` through `pipeline`.
fn full(
    encoder: &mut wgpu::CommandEncoder,
    pipeline: &wgpu::RenderPipeline,
    group: &wgpu::BindGroup,
    target: &wgpu::TextureView,
) {
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("occlusion-3d"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: target,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::WHITE),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, group, &[]);
    pass.draw(0..3, 0..1);
}

#[cfg(test)]
mod tests {
    use wgpu::naga;

    #[test]
    fn the_shader_validates_and_writes_as_webgl2_s_glsl() {
        let source = crate::shader::OCCLUSION_3D;
        let module = naga::front::wgsl::parse_str(source)
            .unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
        let info = naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(source)));
        crate::shader_check::webgl2(&module, &info).expect("WebGL2 runs it");
    }
}
