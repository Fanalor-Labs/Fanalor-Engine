//! Worlds drawn on their own, opened and dropped from a layout.

use super::UiFrame;
use crate::app::side_world::{SideWorldError, SideWorldId, SideWorldSource};

impl UiFrame<'_> {
    /// Spawns `source` into a side world of its own — a copy of a scene or
    /// a prefab beside the app's world, resolved through the app's stores,
    /// drawn but never ticked, stepped, animated, heard or replicated — and
    /// answers its id, or why it could not be opened. Merge it into the 3D
    /// view through [`EditorView3D::merged`](crate::EditorView3D::merged);
    /// it is first drawn the next frame, its assets resolved then. It
    /// stays open until [`drop_side_world`](Self::drop_side_world).
    pub fn open_side_world(
        &mut self,
        source: &SideWorldSource,
    ) -> Result<SideWorldId, SideWorldError> {
        self.side_worlds.open(source, self.registry, self.prefabs)
    }

    /// Drops the side world `id`: its entities go now, and the models only
    /// it named before the next frame draws, as a scene change lets go of
    /// the old scene's. Whether it was open.
    pub fn drop_side_world(&mut self, id: SideWorldId) -> bool {
        self.side_worlds.drop_world(id)
    }

    /// How many side worlds are open: what a tool that opens them checks
    /// it dropped every one.
    pub fn side_worlds_open(&self) -> usize {
        self.side_worlds.len()
    }
}
