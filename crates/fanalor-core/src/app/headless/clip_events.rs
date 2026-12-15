//! What a headless run's clips fired, as a game's tick is handed it.

use fanalor_scene::ClipEventFired;

use super::Headless;

impl Headless {
    /// The events the last frame's clips fired: what the next frame's tick
    /// is handed as `clip_events`, each once (`Tick::clip_events`).
    pub fn clip_events(&self) -> &[ClipEventFired] {
        self.app.clip_events()
    }
}
