//! What the surfaces of a world's meshes draw with, loaded before a frame
//! draws them.

use std::collections::HashSet;

use fanalor_assets::{AssetPath, Materials, TextureLayers, Textures};
use fanalor_ecs::World;
use fanalor_jobs::JobPool;
use fanalor_render::texture::TextureUse;
use fanalor_render::wgpu::{Device, Queue};

use super::MeshInstance3D;

/// Loads the material every mesh in `world` names, and the images each
/// surface material names, with the smaller levels it reads — before a
/// frame draws them, so the draw list and the frame read the stores without
/// changing them. A hash lookup for what is loaded already.
///
/// A render texture named as a surface's image is made as any texture is:
/// the camera drawing into it fills it earlier in the frame, and the
/// surface shows its picture — 2D on a 3D surface.
pub fn resolve_world(
    world: &World,
    materials: &mut Materials,
    textures: &mut Textures,
    device: &Device,
    queue: &Queue,
) {
    let wanted = resolve_materials(world, materials, textures);
    wanted.load(textures, device, queue, &JobPool::new(0));
}

/// What the surfaces of a world name that is not loaded: what
/// [`resolve_materials`] answers.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WantedImages {
    /// Pictures, and what each is read as.
    pub pictures: Vec<(AssetPath, TextureUse)>,
    /// Textures whose layers are images.
    pub layers: Vec<TextureLayers>,
}

impl WantedImages {
    /// Whether all there is to draw is loaded.
    pub fn is_empty(&self) -> bool {
        self.pictures.is_empty() && self.layers.is_empty()
    }

    /// Loads them, what is decoded for the first time across `jobs`
    /// ([`load_all_for`](Textures::load_all_for),
    /// [`load_layers`](Textures::load_layers)).
    pub fn load(self, textures: &mut Textures, device: &Device, queue: &Queue, jobs: &JobPool) {
        textures.load_all_for(device, queue, self.pictures, jobs);
        textures.load_layers(device, queue, self.layers, jobs);
    }

    /// Loads them as they are to be, waiting for the smaller levels they lack
    /// ([`finish_levels`](Textures::finish_levels),
    /// [`finish_layers`](Textures::finish_layers)).
    pub fn finish(self, textures: &mut Textures, device: &Device, queue: &Queue, jobs: &JobPool) {
        textures.finish_levels(device, queue, &self.pictures, jobs);
        textures.finish_layers(device, queue, self.layers, jobs);
    }
}

/// The first half of [`resolve_world`]: loads the materials, and answers
/// the images they name that `textures` has not loaded, or not with the
/// smaller levels they read, to load across a pool. Empty, and nothing
/// allocated for it, on all but the first frame that draws them.
pub fn resolve_materials(
    world: &World,
    materials: &mut Materials,
    textures: &mut Textures,
) -> WantedImages {
    let mut wanted = WantedImages::default();
    let mut seen = HashSet::new();
    for (_, instance) in world.query::<MeshInstance3D>() {
        let Some(path) = &instance.material else {
            continue;
        };
        let handle = materials.load(path);
        // Many meshes share one.
        if !seen.insert(handle) {
            continue;
        }
        let Some(surface) = materials.get(handle).and_then(|m| m.surface()) else {
            continue;
        };
        for (image, read_as) in surface.image_uses() {
            if !textures.is_ready_for(image, read_as) {
                wanted.pictures.push((image.clone(), read_as));
            }
        }
        for (images, read_as) in surface.layer_uses() {
            if !textures.has_layers(images, read_as) {
                wanted.layers.push(TextureLayers::of((images, read_as)));
            }
        }
    }
    wanted
}
