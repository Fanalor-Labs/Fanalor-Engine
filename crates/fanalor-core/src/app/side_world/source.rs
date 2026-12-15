//! What a side world is spawned from, and why it could not be.

use std::fmt;

use fanalor_assets::AssetPath;
use fanalor_ecs::World;
use fanalor_scene::format::{from_scene_file, SceneFile};
use fanalor_scene::{prefab, ComponentRegistry, Placement, Prefabs, SceneError};

/// What a side world is spawned from.
#[derive(Debug, Clone)]
pub enum SideWorldSource {
    /// A scene already read — one prefab mode set aside: its entities
    /// as the file holds them, ids included.
    Loaded(SceneFile),
    /// The prefab or model at this path, spawned as authored, as
    /// [`Tick::spawn`](crate::Tick::spawn) spawns one: its nested prefabs
    /// followed.
    Prefab(AssetPath),
    /// The scene at this path, read as a level is, its prefab instances
    /// brought in step with their files after.
    Scene(AssetPath),
}

/// Why a side world could not be opened.
#[derive(Debug)]
#[non_exhaustive]
pub enum SideWorldError {
    /// The file would not read (the prefab store said why, once).
    Unreadable(AssetPath),
    /// Its entities would not spawn: a component whose data does not fit.
    Spawn(SceneError),
}

impl fmt::Display for SideWorldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreadable(path) => write!(f, "{} would not read", path.as_str()),
            Self::Spawn(e) => write!(f, "its entities would not spawn: {e}"),
        }
    }
}

impl std::error::Error for SideWorldError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Unreadable(_) => None,
            Self::Spawn(e) => Some(e),
        }
    }
}

impl From<SceneError> for SideWorldError {
    fn from(e: SceneError) -> Self {
        Self::Spawn(e)
    }
}

impl SideWorldSource {
    /// A world holding a copy of what this names, spawned through
    /// `registry`, its prefabs read from `prefabs`.
    pub(super) fn spawn(
        &self,
        registry: &ComponentRegistry,
        prefabs: &mut Prefabs,
    ) -> Result<World, SideWorldError> {
        let mut world = World::new();
        match self {
            Self::Loaded(file) => from_scene_file(file, registry, &mut world)?,
            Self::Prefab(path) => {
                let handle = prefabs.load(path);
                let read = prefabs.get(handle);
                // A file that would not read is the store's empty stand-in,
                // with no source: it has said why.
                if read.source().is_none() {
                    return Err(SideWorldError::Unreadable(path.clone()));
                }
                prefab::spawn(&mut world, registry, read, Placement::AsAuthored)?;
            }
            Self::Scene(path) => {
                let handle = prefabs.load_scene(path);
                let read = prefabs.get(handle);
                if read.source().is_none() {
                    return Err(SideWorldError::Unreadable(path.clone()));
                }
                prefab::spawn_scene(&mut world, registry, read)?;
                prefab::sync_all(&mut world, registry, prefabs);
            }
        }
        Ok(world)
    }
}
