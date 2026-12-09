//! What a loaded model is — the handles of its parts and the tree they
//! hang from — and the stores loading one fills.

use fanalor_render::render3d::Mesh3D;
use fanalor_render::wgpu::{Device, Queue};
use fanalor_render::Texture;

use crate::handle::Handle;
use crate::material::Material;
use crate::materials::Materials;
use crate::meshes::Meshes;
use crate::path::AssetPath;
use crate::textures::Textures;

/// One loaded model: the handles of its parts in the stores, and its node
/// tree, cameras and lights as the file has them (a scene spawns them;
/// stage 144). A model that was refused has no parts and says why.
#[derive(Debug, Default)]
pub struct ModelAsset {
    /// Each mesh, in the file's order.
    pub meshes: Vec<ModelMesh>,
    /// Each material, in the file's order.
    pub materials: Vec<ModelMaterial>,
    /// Each image's texture, in the file's order. While they wait for a
    /// device ([`Models::awaits_images`](crate::Models::awaits_images)),
    /// what an earlier load with one uploaded, or none; empty for a file
    /// with no images.
    pub images: Vec<Handle<Texture>>,
    /// The node tree.
    pub nodes: Vec<fanalor_gltf::Node>,
    /// The nodes the model is placed from.
    pub roots: Vec<usize>,
    /// The cameras the nodes carry.
    pub cameras: Vec<fanalor_gltf::Camera>,
    /// The lights the nodes carry, in `KHR_lights_punctual`'s units.
    pub lights: Vec<fanalor_gltf::Light>,
    /// Why the file was refused — its parts are then empty — or `None`.
    pub error: Option<String>,
}

/// One mesh of a model.
#[derive(Debug, Clone)]
pub struct ModelMesh {
    /// The name the file gives it.
    pub name: Option<String>,
    /// Its primitives.
    pub primitives: Vec<ModelPrimitive>,
}

/// One primitive of a model's mesh: what a `MeshInstance3D` draws.
#[derive(Debug, Clone)]
pub struct ModelPrimitive {
    /// Its sub-asset path: what a scene names it by.
    pub path: AssetPath,
    /// Its mesh in [`Meshes`].
    pub mesh: Handle<Mesh3D>,
    /// Its material's sub-asset path; `None` for glTF's default material.
    pub material: Option<AssetPath>,
}

/// One material of a model.
#[derive(Debug, Clone)]
pub struct ModelMaterial {
    /// The name the file gives it.
    pub name: Option<String>,
    /// Its sub-asset path.
    pub path: AssetPath,
    /// Its surface material in [`Materials`].
    pub handle: Handle<Material>,
}

/// The stores a model's parts go into. Its meshes and materials are CPU
/// data; its images need a device, so they go only where there is one.
pub struct ModelSinks<'a> {
    /// Where its primitives go.
    pub meshes: &'a mut Meshes,
    /// Where its materials go.
    pub materials: &'a mut Materials,
    /// Where its images go, or `None` with no device — a headless server's
    /// mesh colliders. A model loaded without them waits for
    /// [`Models::install_images`](crate::Models::install_images); its
    /// meshes are stored all the same.
    pub images: Option<ImageSink<'a>>,
}

/// Where a model's images go: the texture store and the device they
/// upload to.
pub struct ImageSink<'a> {
    /// The store each image is provided to, under its sub-asset path.
    pub textures: &'a mut Textures,
    /// The device images upload to.
    pub device: &'a Device,
    /// The queue images upload through.
    pub queue: &'a Queue,
}

impl ImageSink<'_> {
    /// The same sink, borrowed for a shorter call: one per model loaded
    /// in a loop.
    pub fn reborrow(&mut self) -> ImageSink<'_> {
        ImageSink {
            textures: &mut *self.textures,
            device: self.device,
            queue: self.queue,
        }
    }
}
