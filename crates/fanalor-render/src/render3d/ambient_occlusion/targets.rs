//! A view's textures for its ambient occlusion: the depth, and the occlusion
//! at half its size, twice, as the blur goes from one to the other.

use std::sync::atomic::{AtomicU64, Ordering};

use crate::render3d::depth::DEPTH_FORMAT;

/// What the occlusion is drawn in: four bytes every backend draws into and
/// reads.
pub(super) const OCCLUSION_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// What each view's are told apart by: a group that binds them is made again
/// when another's are bound.
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// The textures of one size of view, destroyed when dropped.
#[derive(Debug)]
pub(in crate::render3d) struct OcclusionTargets {
    id: u64,
    size: (u32, u32),
    depth: wgpu::TextureView,
    /// The finished one first.
    halves: [wgpu::TextureView; 2],
    textures: [wgpu::Texture; 3],
}

impl OcclusionTargets {
    /// Those of a view `width` × `height`, each at least 1.
    pub fn new(device: &wgpu::Device, width: u32, height: u32) -> Self {
        let make = |label, format, (width, height)| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
        };
        let size = (width.max(1), height.max(1));
        let half = (size.0.div_ceil(2), size.1.div_ceil(2));
        let textures = [
            make("occlusion-depth-3d", DEPTH_FORMAT, size),
            make("occlusion-3d", OCCLUSION_FORMAT, half),
            make("occlusion-blur-3d", OCCLUSION_FORMAT, half),
        ];
        let view = |at: usize| textures[at].create_view(&wgpu::TextureViewDescriptor::default());
        Self {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            size,
            depth: view(0),
            halves: [view(1), view(2)],
            textures,
        }
    }

    /// What these are told apart by.
    pub fn id(&self) -> u64 {
        self.id
    }

    /// The view's height in pixels.
    pub fn height(&self) -> u32 {
        self.size.1
    }

    /// The opaque surfaces' depth, one sample a pixel.
    pub fn depth(&self) -> &wgpu::TextureView {
        &self.depth
    }

    /// The finished occlusion.
    pub fn occlusion(&self) -> &wgpu::TextureView {
        &self.halves[0]
    }

    /// What the blur goes through.
    pub(super) fn between(&self) -> &wgpu::TextureView {
        &self.halves[1]
    }
}

impl Drop for OcclusionTargets {
    fn drop(&mut self) {
        for texture in &self.textures {
            texture.destroy();
        }
    }
}
