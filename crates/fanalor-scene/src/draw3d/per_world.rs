//! What a draw list keeps about one world it draws, from rebuild to
//! rebuild: kept per world gathered, since a merged world's entities
//! ([`Merged3D`](super::Merged3D)) share indices with the list's own.

use super::joints::SkinJoints;
use super::warnings::Warnings;

/// One world's draw state, by entity.
#[derive(Debug, Default)]
pub(super) struct PerWorld {
    /// What was said about its entities, so a broken one is said once.
    pub warned: Warnings,
    /// Its skins' joints found in earlier rebuilds.
    pub joints: SkinJoints,
}
