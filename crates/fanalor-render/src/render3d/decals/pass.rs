//! What the 3D pass keeps for decals: their uniform block and their
//! atlas.

use super::atlas::Atlas;
use super::uniform::{sets, DecalGpu, BLOCK_BYTES, SETS_AT};
use super::{DecalShows3D, Decals3D, MAX_DECALS};
use crate::render3d::surface::SurfaceLayouts;

/// The block the lit surface reads the decals from, and the atlas of their
/// pictures, made with the first that has one.
#[derive(Debug)]
pub(in crate::render3d) struct DecalPass3D {
    block: wgpu::Buffer,
    atlas: Option<Atlas>,
}

impl DecalPass3D {
    pub fn new(device: &wgpu::Device) -> Self {
        Self {
            block: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("decals-3d"),
                size: BLOCK_BYTES,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            atlas: None,
        }
    }

    /// Writes `decals` for the next submit, drawing the pictures the atlas
    /// has not into `encoder`; whether the atlas is another texture than
    /// before. Nothing for a frame with none, whose instances name no set.
    pub fn record(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        layouts: &SurfaceLayouts,
        decals: &Decals3D<'_>,
    ) -> bool {
        if decals.decals.is_empty() {
            return false;
        }
        let mut remade = false;
        if !decals.pictures.is_empty() {
            let atlas = self
                .atlas
                .get_or_insert_with(|| Atlas::new(device, &layouts.sky.sampler));
            remade = atlas.show(device, encoder, decals.pictures);
        }
        let placed: Vec<DecalGpu> = decals
            .decals
            .iter()
            .take(MAX_DECALS)
            .map(|decal| {
                let atlas = self.atlas.as_ref();
                let cell = match decal.shows {
                    DecalShows3D::Picture(at) => decals
                        .pictures
                        .get(at as usize)
                        .and_then(|texture| atlas?.cell(texture)),
                    _ => None,
                };
                // One that names no picture there is keeps its place, as
                // the sets count by it, and lays nothing.
                DecalGpu::new(decal, cell, atlas.map_or(1, Atlas::side))
                    .unwrap_or_else(bytemuck::Zeroable::zeroed)
            })
            .collect();
        queue.write_buffer(&self.block, 0, bytemuck::cast_slice(&placed));
        queue.write_buffer(
            &self.block,
            SETS_AT,
            bytemuck::cast_slice(&sets(decals.sets)),
        );
        remade
    }

    /// The decals' uniform block.
    pub fn block(&self) -> &wgpu::Buffer {
        &self.block
    }

    /// The atlas, once a picture is in it.
    pub fn atlas(&self) -> Option<&wgpu::TextureView> {
        self.atlas.as_ref()?.view()
    }
}
