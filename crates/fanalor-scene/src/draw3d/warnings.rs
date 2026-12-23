//! What a draw list has said about one world's entities, so each problem
//! is said once: kept per world gathered, since a merged world's entities
//! ([`Merged3D`](super::Merged3D)) share indices with the list's own.
//! The skins' joints found are kept beside them, per world for the same
//! reason.

use std::collections::HashSet;

use fanalor_ecs::Entity;

use super::joints::SkinJoints;
use super::skins::SkinWarnings;
use super::sprite_warnings::SpriteWarnings;

/// One world's warnings, by entity.
#[derive(Debug, Default)]
pub(super) struct Warnings {
    /// Meshes whose transform would not draw.
    pub meshes: HashSet<Entity>,
    /// Meshes whose material would not draw.
    pub materials: HashSet<Entity>,
    /// Skins: a joint path naming nothing, a skin refused.
    pub skins: SkinWarnings,
    /// Not a warning: the skins' joints found in earlier rebuilds, kept
    /// with the world they were found in.
    pub joints: SkinJoints,
    /// Sprites, by entity and reason, while it holds.
    pub sprites: SpriteWarnings,
}
