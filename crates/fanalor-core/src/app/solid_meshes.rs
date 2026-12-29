//! The triangles of the world's mesh colliders, in the 3D physics' hands
//! before anything asks it: a mesh is solid whether or not a step runs
//! (decision d172).

use fanalor_assets::Meshes;
use fanalor_ecs::ChangeCursor;
use fanalor_scene::{Collider3D, ColliderShape3D};

use super::App;

impl App {
    /// Loads the model of every mesh collider that is new, and hands the
    /// 3D physics the meshes as they are now: at the top of a frame, before
    /// its steps, and after each fixed tick, so that a floor holds from the
    /// first tick that sees it — one a tick put in, from the next.
    ///
    /// Costs a world with no 3D collider one look, and one whose colliders
    /// nobody wrote a comparison or two: which colliders to look at comes
    /// from the storage's log of writes (decision d165).
    pub(super) fn ready_mesh_colliders(&mut self) {
        let Some(colliders) = self.world.components::<Collider3D>() else {
            return;
        };
        let is_mesh =
            |collider: &Collider3D| matches!(collider.shape, ColliderShape3D::Mesh { .. });
        let news = match colliders.changes(&mut self.mesh_colliders) {
            Some(written) => written
                .iter()
                .any(|&entity| colliders.get(entity).is_some_and(is_mesh)),
            None => colliders.iter().any(|(_, collider)| is_mesh(collider)),
        };
        if news {
            self.resolve_models();
            self.world3d.meshes.get_or_insert_with(Meshes::new);
        }
        if self.materials.is_none() {
            // Nowhere to load a model into yet: asked again until there is.
            self.mesh_colliders = ChangeCursor::default();
        }
        if let Some(meshes) = self.world3d.meshes.as_ref() {
            self.physics_world_3d.read_meshes(meshes);
        }
    }
}
