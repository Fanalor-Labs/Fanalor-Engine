//! What the 3D pass keeps for decals: their uniform block and their
//! atlas.

use super::atlas::{Atlas, KEPT_FOR};
use super::uniform::{sets, DecalGpu, BLOCK_BYTES, SETS_AT};
use super::{DecalShows3D, Decals3D, MAX_DECALS};

/// The block the lit surface reads the decals from, and the atlas of their
/// pictures, made with the first that has one and let go once none has for
/// as long as a picture is kept.
#[derive(Debug)]
pub(in crate::render3d) struct DecalPass3D {
    block: wgpu::Buffer,
    atlas: Option<Atlas>,
    /// The shots since one showed a picture.
    unused: u64,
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
            unused: 0,
        }
    }

    /// Writes `decals` for the next submit, drawing the pictures the atlas
    /// has not into `encoder`; whether the atlas is another texture than
    /// before, or gone. Nothing else for a frame with none, whose instances
    /// name no set.
    pub fn record(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        decals: &Decals3D<'_>,
    ) -> bool {
        let remade = if decals.decals.is_empty() || decals.pictures.is_empty() {
            self.let_go()
        } else {
            self.unused = 0;
            let atlas = self.atlas.get_or_insert_with(|| Atlas::new(device));
            atlas.show(device, encoder, decals.pictures)
        };
        if decals.decals.is_empty() {
            return remade;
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

    /// Counts a shot with no picture, and lets go of the atlas, with the
    /// pictures it holds, after as many as a picture is kept through;
    /// whether it did.
    fn let_go(&mut self) -> bool {
        self.unused += 1;
        self.unused >= KEPT_FOR && self.atlas.take().is_some()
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

#[cfg(test)]
mod tests {
    use glam::{Affine3A, Vec3};

    use super::super::DecalInstance3D;
    use super::*;
    use crate::{Filter, Texture};

    #[test]
    fn an_atlas_no_picture_is_shown_from_is_let_go() {
        let Some((device, queue)) = crate::render3d::surface::limits_tests::webgl2_device() else {
            eprintln!("no adapter: skipping");
            return;
        };
        let mut pass = DecalPass3D::new(&device);
        let mut encoder = device.create_command_encoder(&Default::default());
        let mut record = |pass: &mut DecalPass3D, decals: &Decals3D<'_>| {
            pass.record(&device, &queue, &mut encoder, decals)
        };
        let picture = Texture::from_rgba8(&device, &queue, "one", &[255; 4], 1, 1, Filter::Linear)
            .expect("a picture");
        let laid =
            |shows| [DecalInstance3D::new(Affine3A::IDENTITY, Vec3::ONE, shows).expect("a box")];
        let (with, disc) = (laid(DecalShows3D::Picture(0)), laid(DecalShows3D::Disc));
        let with = Decals3D {
            decals: &with,
            pictures: &[&picture],
            sets: &[1],
        };
        let disc = Decals3D {
            decals: &disc,
            ..Decals3D::NONE
        };
        assert!(record(&mut pass, &with), "made");
        for shot in 1..KEPT_FOR {
            let none = if shot % 2 == 0 {
                &disc
            } else {
                &Decals3D::NONE
            };
            assert!(!record(&mut pass, none));
        }
        assert!(pass.atlas().is_some(), "kept as long as a picture is");
        assert!(!record(&mut pass, &with), "and shown again: the same one");
        for _ in 1..KEPT_FOR {
            assert!(!record(&mut pass, &Decals3D::NONE));
        }
        assert!(record(&mut pass, &Decals3D::NONE), "bound no more");
        assert!(pass.atlas().is_none());
        assert!(!record(&mut pass, &Decals3D::NONE), "once");
        assert!(record(&mut pass, &with), "made again");
        queue.submit([encoder.finish()]);
    }
}
