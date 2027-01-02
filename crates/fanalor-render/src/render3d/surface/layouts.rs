//! What every surface pipeline and material binds against, made once per
//! renderer: the group layouts, the samplers, the white texture an empty
//! slot binds, the shadow map a frame with no shadow binds and the sky
//! light's table and stand-ins.

pub(super) mod entries;

use super::slots::OwnSlots;
use crate::render3d::shadow::ShadowMap3D;
use crate::render3d::sky_light::SkyLayouts;
use crate::texture::Texture;

/// How many textures a standard surface samples: base colour,
/// metallic-roughness, normal, occlusion, emissive.
pub const SURFACE_TEXTURES: u32 = 5;

/// How many textures the frame's group 0 holds for the fragment stage: the
/// shadow map, the sky's cube and the BRDF table.
pub(super) const FRAME_TEXTURES: u32 = 3;

/// Where a custom surface's uniform block is bound in group 1, after the
/// standard block, its sampler and its five textures.
pub const CUSTOM_BLOCK_BINDING: u32 = 2 + SURFACE_TEXTURES;

/// Where a custom surface's first texture is bound in group 1; the rest
/// follow, [`MAX_CUSTOM_TEXTURES`](super::MAX_CUSTOM_TEXTURES) at most.
pub const CUSTOM_TEXTURE_BINDING: u32 = CUSTOM_BLOCK_BINDING + 1;

/// The most texels along its slope a surface's texture is averaged over
/// where nothing chooses: Godot's default.
pub const DEFAULT_ANISOTROPY: u32 = 4;

/// The most any API takes, and what an adapter that has the filter offers.
pub const MAX_ANISOTROPY: u32 = 16;

/// The group layouts the surface pipelines are built with and the
/// materials bound against, the sampler every surface texture is read
/// through, and the white texture standing in for one not given.
///
/// Cheap to clone: every field is reference-counted.
#[derive(Debug, Clone)]
pub struct SurfaceLayouts {
    /// Group 0: the frame's view, ambient, fog and sky (binding 0), its
    /// light array (binding 1), the shadow map (binding 2, a depth array)
    /// and its comparison sampler (binding 3), the sky's prefiltered cube
    /// (binding 4), the BRDF table (binding 5) and their sampler (6).
    pub frame: wgpu::BindGroupLayout,
    /// Group 0 of the shadow pass: a cascade's frame alone (binding 0) —
    /// the shadow map is what it draws into.
    pub shadow_frame: wgpu::BindGroupLayout,
    /// Group 1: a material's numbers, the sampler and its five textures,
    /// then a custom surface's uniform block and its four textures — bound
    /// by every material, a standard one's empty (a zeroed block, white),
    /// but one naming more than four textures, whose group 1 is this with
    /// eight.
    /// Every binding of it is visible to the vertex stage as well, for a
    /// `vertex_offset()`.
    pub material: wgpu::BindGroupLayout,
    /// Linear within a level and between them, repeating: a UV transform
    /// may tile. Made by [`set_anisotropy`](Self::set_anisotropy).
    pub sampler: wgpu::Sampler,
    /// 1 × 1 white: every factor's texture where none is named. White
    /// reads 1 through either view, so one stands for colour and data.
    pub white: wgpu::TextureView,
    /// Compares a receiver's depth with the shadow map's, filtered
    /// bilinearly: four texels' answers blended, the start of PCF.
    pub shadow_sampler: wgpu::Sampler,
    /// A 1 × 1 shadow map of two layers, bound when a frame casts no
    /// shadow (the light uniform says so, and it is never read as one).
    pub no_shadow: wgpu::TextureView,
    /// The sky light's table, samplers, stand-ins and the sky pipeline's
    /// panorama layout.
    pub sky: SkyLayouts,
    /// Group 2 of a skinned mesh's pipelines, in every pass: its joint
    /// palette, a [`PALETTE_BYTES`](crate::render3d::PALETTE_BYTES) window of one buffer at a dynamic
    /// offset ([`JointPalettes3D`](crate::render3d::JointPalettes3D)).
    pub skin: wgpu::BindGroupLayout,
    /// Group 1 of the particle pipelines: one picture and its sampler, as
    /// the sprite pass binds them ([`bind_group_layout`](crate::texture::bind_group_layout)).
    pub picture: wgpu::BindGroupLayout,
}

impl SurfaceLayouts {
    /// The layouts on `device`, and the white texture uploaded through
    /// `queue`.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let layout = |label, entries: Vec<wgpu::BindGroupLayoutEntry>| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries: &entries,
            })
        };
        Self {
            skin: layout("surface-skin-layout", entries::skin()),
            picture: crate::texture::bind_group_layout(device),
            frame: layout("surface-frame-layout", entries::frame()),
            shadow_frame: layout("surface-shadow-frame-layout", entries::shadow_frame()),
            material: layout("surface-material-layout", entries::material(OwnSlots::Four)),
            sampler: surface_sampler(device, DEFAULT_ANISOTROPY, wgpu::AddressMode::Repeat),
            white: Texture::white(device, queue).view().clone(),
            shadow_sampler: ShadowMap3D::sampler(device),
            no_shadow: ShadowMap3D::new(device, 1, 1).array().clone(),
            sky: SkyLayouts::new(device, queue),
        }
    }

    /// The same, a particle's picture bound against `picture`: the layout
    /// a renderer's textures are already bound with.
    pub(crate) fn with_picture(mut self, picture: wgpu::BindGroupLayout) -> Self {
        self.picture = picture;
        self
    }

    /// Reads surface textures at up to `anisotropy` places along the way
    /// a surface leans from the view, so a floor seen from low over it keeps
    /// its detail where the smaller levels alone would blur it: 1 to
    /// [`MAX_ANISOTROPY`], and 1 reads none. A device without the filter
    /// draws as with 1. A material bound before is remade to take it
    /// ([`SurfaceMaterial3D::is_current`](super::SurfaceMaterial3D::is_current)).
    pub fn set_anisotropy(&mut self, device: &wgpu::Device, anisotropy: u32) {
        self.sampler = surface_sampler(device, anisotropy, wgpu::AddressMode::Repeat);
    }

    /// The same layouts with a sampler that stops at a texture's edges
    /// instead of repeating it: for what shows a picture once, a sprite,
    /// whose border would otherwise blend in the opposite edge — half a
    /// pixel of it at any distance, once the picture has smaller levels.
    /// A material made against either binds to the same pipelines.
    pub fn clamped(&self, device: &wgpu::Device, anisotropy: u32) -> Self {
        Self {
            sampler: surface_sampler(device, anisotropy, wgpu::AddressMode::ClampToEdge),
            ..self.clone()
        }
    }
}

fn surface_sampler(
    device: &wgpu::Device,
    anisotropy: u32,
    past_the_edge: wgpu::AddressMode,
) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("surface"),
        address_mode_u: past_the_edge,
        address_mode_v: past_the_edge,
        address_mode_w: past_the_edge,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        // wgpu makes it 1 where the device has no such filter, and refuses
        // 0, and more than 1 with any filter above not linear.
        anisotropy_clamp: anisotropy.clamp(1, MAX_ANISOTROPY) as u16,
        ..Default::default()
    })
}
