//! The picture an emitter's particles show, as the 3D pass samples it.

use crate::render3d::surface::SurfaceLayouts;
use crate::texture::{Texture, TextureUse};

/// A texture bound for particles in the 3D pass
/// ([`Renderer::particle_picture`](crate::Renderer::particle_picture)): read
/// smoothly whatever filter the project gives its 2D pictures, as every
/// other 3D surface is, stopping at its edges, and with its smaller levels
/// where it is shown whole.
///
/// Made once per texture and kept by whoever draws it, remade when it is no
/// longer [current](Self::is_current).
#[derive(Debug)]
pub struct ParticlePicture3D {
    bind_group: wgpu::BindGroup,
    view: wgpu::TextureView,
    sampler: wgpu::Sampler,
}

impl ParticlePicture3D {
    /// What a particle reads its picture as, and its smaller levels are made
    /// for: a colour seen through its alpha. Added light is that too, its
    /// colour times its alpha.
    pub const READ_AS: TextureUse = TextureUse::Translucent;

    /// `texture` bound against `layout`, sampled as `layouts` samples a
    /// surface. Only a picture shown `whole` has its levels: a sheet's would
    /// mix in the frames beside the one shown.
    pub(crate) fn new(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        layouts: &SurfaceLayouts,
        texture: &Texture,
        whole: bool,
    ) -> Self {
        let view = seen(texture, whole).clone();
        let sampler = layouts.sampler.clone();
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("particle-picture-3d"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        Self {
            bind_group,
            view,
            sampler,
        }
    }

    /// Whether it is what would be made now of `texture` with `layouts`
    /// ([`Renderer::clamped_surface_layouts`](crate::Renderer::clamped_surface_layouts)):
    /// not once the texture was reloaded or got its levels, or the
    /// anisotropy changed.
    pub fn is_current(&self, layouts: &SurfaceLayouts, texture: &Texture, whole: bool) -> bool {
        self.sampler == layouts.sampler && self.view == *seen(texture, whole)
    }

    /// What [`ParticleDraw3D::texture`](super::ParticleDraw3D::texture)
    /// takes.
    pub fn bind_group(&self) -> &wgpu::BindGroup {
        &self.bind_group
    }
}

fn seen(texture: &Texture, whole: bool) -> &wgpu::TextureView {
    if whole {
        texture.view_for(ParticlePicture3D::READ_AS)
    } else {
        texture.view()
    }
}
