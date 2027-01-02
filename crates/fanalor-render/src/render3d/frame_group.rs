//! The main pass's group 0: the frame, its lights, its shadow map, its
//! sky's light, its decals and what stands round each point.

use super::ambient_occlusion::OcclusionTargets;
use super::decals::DecalPass3D;
use super::shadow::ShadowMap3D;
use super::sky_light::EnvironmentMap3D;
use super::surface::SurfaceLayouts;

/// Group 0 of the main pass: the frame's view and its lights, `map`'s
/// layers through the comparison sampler, and `sky`'s prefiltered cube
/// beside the BRDF table — the stand-in map or cube where there is none,
/// which the light uniform says is not read — then `decals`' block and atlas,
/// white before its first picture, and the view's ambient occlusion as
/// `block` says, white where there is none to read.
pub(super) fn frame_group(
    device: &wgpu::Device,
    layouts: &SurfaceLayouts,
    (frame, lights): (&wgpu::Buffer, &wgpu::Buffer),
    map: Option<&ShadowMap3D>,
    sky: Option<&EnvironmentMap3D>,
    decals: &DecalPass3D,
    (block, occlusion): (&wgpu::Buffer, Option<&OcclusionTargets>),
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("frame-3d"),
        layout: &layouts.frame,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: frame.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: lights.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(
                    map.map_or(&layouts.no_shadow, ShadowMap3D::array),
                ),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::Sampler(&layouts.shadow_sampler),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::TextureView(
                    sky.map_or(&layouts.sky.no_cube, EnvironmentMap3D::cube_view),
                ),
            },
            wgpu::BindGroupEntry {
                binding: 5,
                resource: wgpu::BindingResource::TextureView(layouts.sky.table.view()),
            },
            wgpu::BindGroupEntry {
                binding: 6,
                resource: wgpu::BindingResource::Sampler(&layouts.sky.sampler),
            },
            wgpu::BindGroupEntry {
                binding: 7,
                resource: decals.block().as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 8,
                resource: wgpu::BindingResource::TextureView(
                    decals.atlas().unwrap_or(&layouts.white),
                ),
            },
            wgpu::BindGroupEntry {
                binding: 10,
                resource: wgpu::BindingResource::TextureView(
                    occlusion.map_or(&layouts.white, OcclusionTargets::occlusion),
                ),
            },
            wgpu::BindGroupEntry {
                binding: 11,
                resource: block.as_entire_binding(),
            },
        ],
    })
}
