//! The images and atlases emitters name, loaded.

use fanalor_assets::{Atlases, Textures};
use fanalor_ecs::World;
use fanalor_render::wgpu;

use super::ParticleEmitter3D;

/// Loads every 3D emitter's texture and its flipbook's atlas into the
/// stores, so the frame's draw list finds them by path — a spawned emitter,
/// a path edited — as [`sprite3d::resolve_world`](crate::sprite3d::resolve_world)
/// does a sprite's: a whole image with its smaller levels.
pub fn resolve_world(
    world: &World,
    textures: &mut Textures,
    atlases: Option<&mut Atlases>,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) {
    let mut atlases = atlases;
    for (_, emitter) in world.query::<ParticleEmitter3D>() {
        if let Some((path, read_as)) = emitter.whole_image() {
            if !textures.is_ready_for(path, read_as) {
                textures.load_for(device, queue, path, &[read_as]);
            }
        } else if let Some(path) = &emitter.texture {
            if textures.by_path_handle(path).is_none() {
                textures.load(device, queue, path);
            }
        }
        if let (Some(flipbook), Some(atlases)) = (&emitter.flipbook, atlases.as_deref_mut()) {
            atlases.load(&flipbook.atlas);
        }
    }
}
