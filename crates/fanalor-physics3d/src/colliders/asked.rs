//! What the queries keep between them: which colliders to look at, and the
//! geometry of the meshes no step has built.

use super::nearby::Nearby;
use super::unstepped::Unstepped;

/// What a query brings up to date before it looks.
#[derive(Default)]
pub(super) struct Asked {
    /// Every collider by its bounds.
    pub(super) nearby: Nearby,
    /// The mesh colliders' geometry that the queries built.
    pub(super) unstepped: Unstepped,
}
