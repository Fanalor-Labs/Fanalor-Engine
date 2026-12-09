//! What a headless run loaded for its 3D world: the meshes its colliders
//! are built from and the models they came out of.

use fanalor_assets::{Meshes, Models};

use super::Headless;

impl Headless {
    /// The 3D meshes — built-ins and loaded models' primitives — once a
    /// step or a frame needed them.
    pub fn meshes(&self) -> Option<&Meshes> {
        self.app.world3d.meshes.as_ref()
    }

    /// The glTF models loaded, once one is: without a renderer, only
    /// those a mesh collider names, their images waiting for one.
    pub fn models(&self) -> Option<&Models> {
        self.app.world3d.models()
    }
}
