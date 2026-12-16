//! Stage 181's acceptance: a side world drawn alone (a 3D prefab or model
//! framed whole, a 2D one at its colour, however large), merged into the
//! editor's 3D view at a tint and a placement and out of its pick and
//! outline, never run, said about once per world, and let go whole when
//! dropped. The GPU ones skip without an adapter unless
//! `FANALOR_REQUIRE_GPU=1`.

mod alone;
mod helpers;
mod isolation;
mod merged;
mod sources;
mod sweep;
mod warnings;

/// The side of the square pictures drawn.
const SIZE: u32 = 128;
