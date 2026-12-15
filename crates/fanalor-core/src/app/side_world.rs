//! Worlds drawn on their own (stage 181): a scene or a prefab spawned into
//! a [`World`] of its own beside the app's, resolved through the app's
//! stores — textures, atlases, fonts, materials, meshes and models — and
//! drawn, but never ticked, stepped, animated, heard or replicated: none
//! of the frame's systems reads it, as each reads the app's world.
//!
//! Drawn two ways: alone into a target, framed by its bounds
//! ([`App::draw_side_world`], a prefab's or a scene's thumbnail), or
//! merged into the editor's 3D view at a tint, left out of its ID pass
//! ([`EditorView3D::merged`](crate::app::draw::EditorView3D::merged), the
//! scene around a prefab edited in context).
//!
//! Godot draws an editor preview from a scene instanced into a world of
//! its own; Unity's in-context prefab mode draws the scene behind the
//! prefab through the scene's own renderers, greyed. Decision
//! `docs/decisions/181-a-world-is-drawn-on-its-own-for-previews-and-context.md`.
//!
//! A side world is a copy taken when it is opened: a file changed since
//! is not followed (its images and models are, being the app's).
//! Dropped, its entities go and the models only it named are let go, as
//! a scene change lets go of the old scene's.

mod alone;
mod flat;
mod resolve;
mod source;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, HashSet};

use fanalor_ecs::{Entity, World};
use fanalor_scene::draw3d::Merged3D;
use fanalor_scene::{ComponentRegistry, Prefabs};

pub use source::{SideWorldError, SideWorldSource};

use super::App;

/// A side world, as [`UiFrame::open_side_world`](crate::UiFrame::open_side_world)
/// answers it: never handed out twice in a session, so one dropped names
/// nothing ever again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SideWorldId(u64);

/// A side world drawn among the editor's 3D view
/// ([`EditorView3D::merged`](crate::app::draw::EditorView3D::merged)):
/// its meshes and sprites culled, sorted, lit by the view's world's lights
/// and shadowed with that world's, each colour multiplied by `tint` —
/// never picked or outlined, and a click on one selects nothing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MergedWorld3D {
    /// The side world drawn.
    pub world: SideWorldId,
    /// What its colours are multiplied by, linear RGBA: `[0.5, 0.5, 0.5,
    /// 1.0]` is half strength. Alpha fades only blended surfaces.
    pub tint: [f32; 4],
}

impl MergedWorld3D {
    /// `world` drawn at `strength` — 0.5 is half — of its colour.
    pub fn at_strength(world: SideWorldId, strength: f32) -> Self {
        Self {
            world,
            tint: [strength, strength, strength, 1.0],
        }
    }
}

/// One side world: its entities, and what drawing it alone keeps from one
/// draw to the next.
pub(in crate::app) struct SideWorld {
    /// The world drawn.
    pub world: World,
    /// Entities whose asset handles are not resolved yet: every one, until
    /// a frame with a device resolves them.
    unresolved: Vec<Entity>,
    /// Its 2D batch and targets, made the first time it is drawn alone in
    /// 2D.
    flat: Option<flat::Flat>,
}

/// The side worlds open, by id.
#[derive(Default)]
pub(in crate::app) struct SideWorlds {
    worlds: BTreeMap<SideWorldId, SideWorld>,
    next: u64,
    /// Whether one was dropped since the models were last let go.
    dropped: bool,
    /// Ids asked for that name no side world, said once each.
    warned: HashSet<SideWorldId>,
}

impl std::fmt::Debug for SideWorlds {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SideWorlds")
            .field("open", &self.worlds.len())
            .finish()
    }
}

impl SideWorlds {
    /// Spawns `source` into a world of its own through `registry`, its
    /// prefabs read from `prefabs`; its id, or why it could not be.
    pub fn open(
        &mut self,
        source: &SideWorldSource,
        registry: &ComponentRegistry,
        prefabs: &mut Prefabs,
    ) -> Result<SideWorldId, SideWorldError> {
        let world = source.spawn(registry, prefabs)?;
        let id = SideWorldId(self.next);
        self.next += 1;
        let unresolved = world.entities().collect();
        self.worlds.insert(
            id,
            SideWorld {
                world,
                unresolved,
                flat: None,
            },
        );
        Ok(id)
    }

    /// Takes the side world `id` out — its entities with it; whether it was
    /// open. The models only it named go at the next
    /// [`App::forget_unused_models`].
    pub fn drop_world(&mut self, id: SideWorldId) -> bool {
        let Some(mut side) = self.worlds.remove(&id) else {
            return false;
        };
        // Entity by entity, as a scene's are swept: nothing of it is left
        // for anything holding the world a moment longer.
        let entities: Vec<Entity> = side.world.entities().collect();
        for entity in entities {
            side.world.despawn(entity);
        }
        self.dropped = true;
        true
    }

    /// The side world `id`, if it is open.
    #[cfg(test)]
    pub fn get(&self, id: SideWorldId) -> Option<&SideWorld> {
        self.worlds.get(&id)
    }

    /// Every open side world's world.
    pub fn worlds(&self) -> impl Iterator<Item = &World> {
        self.worlds.values().map(|side| &side.world)
    }

    /// How many are open.
    pub fn len(&self) -> usize {
        self.worlds.len()
    }

    /// `asked`'s side worlds as a draw list merges them; an id that names
    /// none (dropped, or never opened) is left out and said once.
    pub fn merged(&mut self, asked: &[MergedWorld3D]) -> Vec<Merged3D<'_>> {
        for ask in asked {
            if !self.worlds.contains_key(&ask.world) && self.warned.insert(ask.world) {
                log::warn!(
                    "the 3D view asked to merge side world {:?}, which is not open; not drawn",
                    ask.world
                );
            }
        }
        asked
            .iter()
            .filter_map(|ask| {
                self.worlds.get(&ask.world).map(|side| Merged3D {
                    world: &side.world,
                    tint: ask.tint,
                })
            })
            .collect()
    }

    /// Lets go of everything drawing them kept on a device since lost
    /// (`app/recovery.rs`): made again on the next draw. Their asset
    /// handles stay, as the stores keep them.
    pub fn forget_gpu(&mut self) {
        for side in self.worlds.values_mut() {
            side.flat = None;
        }
    }
}

impl App {
    /// Spawns `source` into a side world, its assets resolved before it is
    /// first drawn; see [`UiFrame::open_side_world`](crate::UiFrame::open_side_world).
    pub(in crate::app) fn open_side_world(
        &mut self,
        source: &SideWorldSource,
    ) -> Result<SideWorldId, SideWorldError> {
        let prefabs =
            super::spawning::prefab_store(&mut self.prefabs, &self.asset_root, &self.registry);
        self.side_worlds.open(source, &self.registry, prefabs)
    }

    /// Drops the side world `id` and lets go of the models only it named;
    /// whether it was open.
    pub(in crate::app) fn drop_side_world(&mut self, id: SideWorldId) -> bool {
        let dropped = self.side_worlds.drop_world(id);
        self.forget_unused_models();
        dropped
    }

    /// Lets go of every loaded model neither the world nor an open side
    /// world names (`World3D::forget_unused_models`): after a scene change,
    /// and after side worlds were dropped. Answers how many went.
    pub(in crate::app) fn forget_unused_models(&mut self) -> usize {
        self.side_worlds.dropped = false;
        let worlds: Vec<&World> = std::iter::once(&self.world)
            .chain(self.side_worlds.worlds())
            .collect();
        self.world3d
            .forget_unused_models(&worlds, self.renderer.is_some())
    }

    /// After a layout that dropped side worlds
    /// ([`UiFrame::drop_side_world`](crate::UiFrame::drop_side_world)):
    /// the models only they named go.
    pub(in crate::app) fn release_dropped_side_worlds(&mut self) {
        if self.side_worlds.dropped {
            self.forget_unused_models();
        }
    }
}
