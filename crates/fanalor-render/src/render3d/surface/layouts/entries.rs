//! What each group of a surface pipeline binds, entry by entry, and which
//! stages see it: what the layouts are made of, and what the budgets are
//! counted from.

use super::super::compose::CUSTOM_TEXTURES;
use super::super::slots::OwnSlots;
use super::{CUSTOM_BLOCK_BINDING, CUSTOM_TEXTURE_BINDING, SURFACE_TEXTURES};
use crate::render3d::skin::PALETTE_BYTES;

const BOTH: wgpu::ShaderStages = wgpu::ShaderStages::VERTEX_FRAGMENT;
const FRAGMENT: wgpu::ShaderStages = wgpu::ShaderStages::FRAGMENT;

fn entry(
    binding: u32,
    visibility: wgpu::ShaderStages,
    ty: wgpu::BindingType,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty,
        count: None,
    }
}

/// A uniform block, whole.
const BLOCK: wgpu::BindingType = wgpu::BindingType::Buffer {
    ty: wgpu::BufferBindingType::Uniform,
    has_dynamic_offset: false,
    min_binding_size: None,
};

/// A texture sampled as `sample_type` through a view of `view_dimension`.
fn texture(
    sample_type: wgpu::TextureSampleType,
    view_dimension: wgpu::TextureViewDimension,
) -> wgpu::BindingType {
    wgpu::BindingType::Texture {
        sample_type,
        view_dimension,
        multisampled: false,
    }
}

const FILTERED: wgpu::TextureSampleType = wgpu::TextureSampleType::Float { filterable: true };

const FILTERING: wgpu::BindingType =
    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);

/// The main pass's group 0.
pub fn frame() -> Vec<wgpu::BindGroupLayoutEntry> {
    use wgpu::TextureViewDimension::{Cube, D2Array, D2};
    vec![
        // The view, the ambient, the fog and the sky.
        entry(0, BOTH, BLOCK),
        // The light array, read where a surface is lit.
        entry(1, FRAGMENT, BLOCK),
        // The shadow map and the sampler comparing with it.
        entry(
            2,
            FRAGMENT,
            texture(wgpu::TextureSampleType::Depth, D2Array),
        ),
        entry(
            3,
            FRAGMENT,
            wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
        ),
        // The sky's light: its cube, the BRDF table, their sampler.
        entry(4, FRAGMENT, texture(FILTERED, Cube)),
        entry(5, FRAGMENT, texture(FILTERED, D2)),
        entry(6, FRAGMENT, FILTERING),
        // The decals and the atlas of their pictures (`render3d::decals`).
        entry(7, FRAGMENT, BLOCK),
        entry(8, FRAGMENT, texture(FILTERED, D2)),
        // The ambient occlusion, its depth in three of its bytes, and the
        // block that says how to read it.
        entry(
            10,
            FRAGMENT,
            texture(wgpu::TextureSampleType::Float { filterable: false }, D2),
        ),
        entry(11, FRAGMENT, BLOCK),
    ]
}

/// The shadow and ID passes' group 0: the frame's block alone.
pub fn shadow_frame() -> Vec<wgpu::BindGroupLayoutEntry> {
    vec![entry(0, BOTH, BLOCK)]
}

/// Group 1, whose textures of a material's own are as `slots` says: the
/// standard block, the sampler, the standard five, the material's block,
/// then those.
///
/// Every binding of it is seen by the vertex stage too: a material's
/// `vertex_offset()` may read any of them (#259).
pub fn material(slots: OwnSlots) -> Vec<wgpu::BindGroupLayoutEntry> {
    let image = texture(FILTERED, wgpu::TextureViewDimension::D2);
    let layers = texture(FILTERED, wgpu::TextureViewDimension::D2Array);
    let mut entries = vec![entry(0, BOTH, BLOCK), entry(1, BOTH, FILTERING)];
    entries.extend((0..SURFACE_TEXTURES).map(|i| entry(2 + i, BOTH, image)));
    entries.push(entry(CUSTOM_BLOCK_BINDING, BOTH, BLOCK));
    entries.extend((0..CUSTOM_TEXTURES).map(|slot| {
        let image = if slots.is_layered(slot) {
            layers
        } else {
            image
        };
        entry(CUSTOM_TEXTURE_BINDING + slot as u32, BOTH, image)
    }));
    entries
}

/// Group 2 of a skinned mesh's pipelines: its joint palette.
pub fn skin() -> Vec<wgpu::BindGroupLayoutEntry> {
    vec![entry(
        0,
        wgpu::ShaderStages::VERTEX,
        wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: true,
            min_binding_size: wgpu::BufferSize::new(PALETTE_BYTES),
        },
    )]
}
