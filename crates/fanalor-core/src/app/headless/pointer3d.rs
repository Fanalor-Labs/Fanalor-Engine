//! What a headless run's pointers did in the 3D world, as a game's tick is
//! handed it.

use super::Headless;

impl Headless {
    /// The events the last frame's pointers gave in the 3D world: what its
    /// tick was handed as `pointer_events_3d`, each once.
    pub fn pointer_events_3d(&self) -> &[crate::PointerEvent3D] {
        self.app.pointer_events_3d()
    }

    /// The pointers over the 3D world, as the last frame left them.
    pub fn pointer_3d(&self) -> &crate::Pointer3D {
        &self.app.pointer_3d
    }
}
