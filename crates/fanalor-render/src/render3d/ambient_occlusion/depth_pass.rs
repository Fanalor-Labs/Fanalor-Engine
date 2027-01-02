//! The depth drawn before the 3D pass: its opaque and cut-out draws, by the
//! same vertex stage and the same cut, one sample a pixel.

use crate::render3d::depth::DEPTH_CLEAR;
use crate::render3d::depth_draws::{depth_key, draw_depth};
use crate::render3d::scene::{MeshDraw3D, Scene3D};
use crate::render3d::skin::JointPalettes3D;
use crate::render3d::surface::{AlphaClass, SurfaceBank};

/// Draws `scene`'s depth into `target`, cleared first: every draw of it that
/// leaves one in the main pass, sprites aside. `group` is the main pass's group 0 with no
/// occlusion bound, so whatever a cut-out's `surface()` reads there it reads
/// here; `instances` are the main pass's, uploaded.
pub(super) fn draw(
    device: &wgpu::Device,
    encoder: &mut wgpu::CommandEncoder,
    bank: &mut SurfaceBank,
    target: &wgpu::TextureView,
    scene: &Scene3D<'_>,
    (group, instances, palettes): (&wgpu::BindGroup, Option<&wgpu::Buffer>, &JointPalettes3D),
) {
    let solid = |draw: &&MeshDraw3D<'_>| {
        draw.material.alpha() != AlphaClass::Blend && draw.material.surface().ambient_occlusion
    };
    bank.begin();
    for draw in scene.draws.iter().filter(solid) {
        if let Some(key) = depth_key(draw, bank.pass()) {
            bank.prepare(device, key, draw.material.shader());
        }
    }
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("occlusion-depth-3d"),
        color_attachments: &[],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: target,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Clear(DEPTH_CLEAR),
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    let Some(instances) = instances else {
        return;
    };
    pass.set_bind_group(0, group, &[]);
    let draws = scene.draws.iter().filter(solid);
    draw_depth(
        &mut pass,
        bank,
        (instances, scene.instances.len() as u32),
        palettes,
        draws.map(|draw| (draw, draw.instances.clone())),
    );
}
