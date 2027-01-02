//! The images decals show, loaded.

use fanalor_assets::Textures;
use fanalor_ecs::World;
use fanalor_render::wgpu;

use super::Decal3D;

/// Loads every decal's picture into `textures` with its smaller levels, so
/// the frame's draw list finds it by path — one just left, a path edited.
pub fn resolve_world(
    world: &World,
    textures: &mut Textures,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
) {
    for (_, decal) in world.query::<Decal3D>() {
        if let Some((path, read_as)) = decal.whole_image() {
            if !textures.is_ready_for(path, read_as) {
                textures.load_for(device, queue, path, &[read_as]);
            }
        }
    }
}
