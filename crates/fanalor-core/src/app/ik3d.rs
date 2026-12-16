//! 3D IK's part of the frame (stage 176): the poses the last frame's
//! solve wrote put back before the clips, and this frame's solved after
//! the steps, the pose blend and the game's late turn.
//!
//! Late, so a target a body carries is reached where the body is drawn
//! this frame, not where the last step left it; before the camera rigs,
//! so a camera aimed at a hand sees it where it is drawn. Only while the
//! world simulates: an editor authoring a scene sees the clips' pose, not
//! the IK's (d148's rule for 2D, kept). 2D's IK stays with the clips
//! (`animation.rs`).

use crate::app::App;

impl App {
    /// Puts back what the last frame's IK wrote, before the clips pose the
    /// joints; see [`fanalor_scene::ik3d::Ik3D::put_back`]. Not while the
    /// simulation is off: a paused world keeps drawing the solved pose.
    pub(super) fn put_back_ik_3d(&mut self) {
        if self.simulation.is_running() {
            self.ik3d.put_back(&mut self.world);
        }
    }

    /// Solves every 3D limb and look-at, while the world simulates.
    pub(super) fn solve_ik_3d(&mut self) {
        if self.simulation.is_running() {
            self.ik3d.apply(&mut self.world);
        }
    }
}
