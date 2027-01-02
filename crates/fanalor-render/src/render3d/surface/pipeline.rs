//! One surface pipeline, built for a key from a shader module.

use super::key::{AlphaClass, SurfaceKey, SurfacePass, SurfaceVertex};
use crate::render3d::depth::{DEPTH_COMPARE, DEPTH_FORMAT};
use crate::render3d::instance::Instance3D;
use crate::render3d::pick::pick_id_layout;
use crate::render3d::shadow::{SHADOW_DEPTH_COMPARE, SHADOW_FORMAT};
use crate::render3d::skin::SkinVertex3D;
use crate::render3d::vertex::Vertex3D;
use crate::render3d::winding::Winding;

/// Alpha to coverage's blend: the colour replaces, the alpha keeps the
/// larger of the coverage written and what the sample held — so a covered
/// sample over an opaque clear stays opaque. Over a transparent overlay a
/// covered sample holds the coverage, and the resolved edge lets a little
/// of what is behind through (`coverage − coverage²` of it at most, a
/// quarter at half coverage): WebGL2 has no sample-mask output, so there is
/// no exact answer for both.
const MASK_COVERAGE_BLEND: wgpu::BlendState = wgpu::BlendState {
    color: wgpu::BlendComponent::REPLACE,
    alpha: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Max,
    },
};

/// The vertex buffers `vertex` reads, in their slots: the mesh's vertices
/// (0) and the instances (1), the ID pass's ids next when `ids`, and a
/// skinned mesh's [`SkinVertex3D`] stream last — slot 2, or 3 in the ID
/// pass. [`SkinVertex3D::slot`] says the same to the draw loops.
fn buffers(vertex: SurfaceVertex, ids: bool) -> Vec<Option<wgpu::VertexBufferLayout<'static>>> {
    let mut out = vec![Some(Vertex3D::layout()), Some(Instance3D::layout())];
    if ids {
        out.push(Some(pick_id_layout()));
    }
    if vertex == SurfaceVertex::Skinned {
        out.push(Some(SkinVertex3D::layout()));
    }
    out
}

/// The pipeline for `key` through `module`, into `format` at `samples`.
pub(super) fn build(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
    samples: u32,
    key: SurfaceKey,
) -> wgpu::RenderPipeline {
    match key.pass {
        SurfacePass::Main => {}
        SurfacePass::Shadow => {
            let depth = (SHADOW_FORMAT, SHADOW_DEPTH_COMPARE);
            return build_depth(device, layout, module, depth, key);
        }
        SurfacePass::Depth => {
            let depth = (DEPTH_FORMAT, DEPTH_COMPARE);
            return build_depth(device, layout, module, depth, key);
        }
        SurfacePass::Id => return build_id(device, layout, module, format, key),
    }
    let coverage = samples > 1;
    let (entry, blend, write) = match key.alpha {
        AlphaClass::Opaque => ("fs_opaque", None, true),
        AlphaClass::Mask if coverage => ("fs_mask_coverage", Some(MASK_COVERAGE_BLEND), true),
        AlphaClass::Mask => ("fs_mask", None, true),
        AlphaClass::Blend => (
            "fs_blend",
            Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            false,
        ),
    };
    let label = format!("surface-3d-{key:?}");
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(&label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some(key.vertex.entry(SurfacePass::Main)),
            compilation_options: Default::default(),
            buffers: &buffers(key.vertex, false),
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: primitive(key),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(write),
            depth_compare: Some(DEPTH_COMPARE),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState {
            count: samples,
            mask: !0,
            alpha_to_coverage_enabled: key.alpha == AlphaClass::Mask && coverage,
        },
        multiview_mask: None,
        cache: None,
    })
}

/// Which way `key`'s fronts wind and which faces it culls: a flat model's
/// fronts cannot be trusted, and a double-sided surface shows both —
/// neither culls. The shadow pass culls as the main one does, so a
/// one-sided surface casts from its front alone, as it is seen.
fn primitive(key: SurfaceKey) -> wgpu::PrimitiveState {
    let front_face = match key.winding {
        Winding::Clockwise => wgpu::FrontFace::Cw,
        Winding::CounterClockwise | Winding::Flat => wgpu::FrontFace::Ccw,
    };
    let cull_mode = (!key.double_sided && key.winding != Winding::Flat).then_some(wgpu::Face::Back);
    wgpu::PrimitiveState {
        topology: wgpu::PrimitiveTopology::TriangleList,
        front_face,
        cull_mode,
        ..Default::default()
    }
}

/// The pipeline of a pass that draws depth alone for `key`, into `format`
/// kept where `compare` says: the shadow pass's into a cascade's layer,
/// standard depth (nearest the light is 0), the vertex stage flattening
/// casters in front of the cascade onto its near face; and the camera's own,
/// reversed as the main pass's is. An opaque surface has no fragment stage; a
/// masked one runs `surface()` for its alpha and is cut out (`fs_cutout`). A
/// blended surface leaves no depth and never asks.
fn build_depth(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    (format, compare): (wgpu::TextureFormat, wgpu::CompareFunction),
    key: SurfaceKey,
) -> wgpu::RenderPipeline {
    let fragment = (key.alpha == AlphaClass::Mask).then(|| wgpu::FragmentState {
        module,
        entry_point: Some("fs_cutout"),
        compilation_options: Default::default(),
        targets: &[],
    });
    let label = format!("surface-3d-{key:?}");
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(&label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some(key.vertex.entry(key.pass)),
            compilation_options: Default::default(),
            buffers: &buffers(key.vertex, false),
        },
        fragment,
        primitive: primitive(key),
        depth_stencil: Some(wgpu::DepthStencilState {
            format,
            depth_write_enabled: Some(true),
            depth_compare: Some(compare),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

/// The ID pass's pipeline for `key`: the instance's id and the fragment's
/// depth into `format` — the pick's
/// [`PICK_FORMAT`](crate::render3d::PICK_FORMAT) or the outline's
/// [`MASK_FORMAT`](crate::render3d::MASK_FORMAT), which keeps the id
/// alone — depth tested and written as the main pass
/// is (reversed Z), one sample, the ids from a third vertex buffer
/// ([`pick_id_layout`]). An opaque surface writes wherever it covers
/// (`fs_id`); a masked or blended one runs `surface()` and writes only
/// where it shows (`fs_id_cutout`). Culled as the main pass culls, so a
/// one-sided surface is picked from the side it is seen from.
fn build_id(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
    key: SurfaceKey,
) -> wgpu::RenderPipeline {
    let entry = match key.alpha {
        AlphaClass::Opaque => "fs_id",
        AlphaClass::Mask | AlphaClass::Blend => "fs_id_cutout",
    };
    let label = format!("surface-3d-{key:?}");
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(&label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some(key.vertex.entry(SurfacePass::Id)),
            compilation_options: Default::default(),
            buffers: &buffers(key.vertex, true),
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: primitive(key),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(DEPTH_COMPARE),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}
