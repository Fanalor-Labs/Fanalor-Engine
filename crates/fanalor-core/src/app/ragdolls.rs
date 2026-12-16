//! Ragdolls' part of the frame (stage 177a): parts spawned and released
//! after the game's tick, before the clips and the steps; the joints
//! driven after the steps and the pose blend, before the game's late turn
//! and IK.
//!
//! Spawned after the tick, so a ragdoll the tick switched on falls in the
//! steps of the same frame, and before the clips, so its parts start where
//! the last frame drew the joints. Driven after the blend, so a joint is
//! drawn where its part is drawn this frame, and before the late turn, so
//! a game reads the fallen pose and IK finds its joints held
//! (`fanalor_scene::ragdoll3d::held`). Only while the world simulates: an
//! editor authoring a scene never spawns one.

use crate::app::App;

impl App {
    /// Releases and spawns ragdolls' parts; see
    /// [`fanalor_scene::ragdoll3d::Ragdolls3D::update`].
    pub(super) fn update_ragdolls(&mut self, delta: f32) {
        if self.simulation.is_running() {
            self.ragdolls.update(&mut self.world, delta, &self.ik3d);
        }
    }

    /// Writes each ragdolled joint where its part is drawn; see
    /// [`fanalor_scene::ragdoll3d::drive`]. Paused, the joints stay where
    /// the last drive left them, as the parts do.
    pub(super) fn drive_ragdolls(&mut self) {
        fanalor_scene::ragdoll3d::drive(&mut self.world);
    }
}
